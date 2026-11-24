// Module boundaries that ESLint and the compilers do not see:
// crate dependencies, cycles between layers, required files, and proof that the
// lint rules really reject violations.
import boundaries from 'eslint-plugin-boundaries'
import { cruise } from 'dependency-cruiser'
import extractTSConfig from 'dependency-cruiser/config-utl/extract-ts-config'
import { ESLint } from 'eslint'
import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import path from 'node:path'
import ts from 'typescript-eslint'
import vueParser from 'vue-eslint-parser'
import { moduleRules, moduleSettings } from '../eslint.config.mjs'
import { root } from './modules.mjs'

const FOUNDATION = ['angonan-adb', 'angonan-storage', 'angonan-realtime']
const problems = []
const fail = (message) => problems.push(message)
const dirs = (p) => readdirSync(path.join(root, p)).filter((d) => statSync(path.join(root, p, d)).isDirectory())

/** Crates form a star: only `core` may be used, only `app` may use everything. */
export function checkCrates(packages) {
  const found = []
  for (const p of packages) {
    if (['angonan-app', 'angonan-e2e'].includes(p.name)) continue
    for (const d of p.dependencies) {
      const dev = d.kind === 'dev'
      if (d.name.startsWith('angonan-')) {
        const allowed = p.name === 'angonan-core' || p.name === 'angonan-testkit'
          ? false
          : d.name === 'angonan-core' || (dev && ['angonan-testkit', ...FOUNDATION].includes(d.name))
        if (!allowed) found.push(`crate ${p.name} tidak boleh bergantung pada ${d.name}${dev ? ' (dev)' : ''}`)
      }
      if (/^tauri(-|$)/.test(d.name)) found.push(`crate ${p.name} tidak boleh bergantung pada ${d.name}; hanya app yang boleh`)
      if (d.name === 'angonan-testkit' && !dev) found.push(`crate ${p.name}: testkit hanya untuk test`)
    }
  }
  return found
}

function cargoPackages() {
  const raw = execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--manifest-path', path.join(root, 'src-tauri/Cargo.toml')], { maxBuffer: 64 << 20 })
  return JSON.parse(raw).packages
}

function checkFiles() {
  for (const l of dirs('layers')) {
    const base = path.join(root, 'layers', l)
    for (const f of ['README.md', 'index.ts', 'nuxt.config.ts']) if (!existsSync(path.join(base, f))) fail(`layers/${l}: ${f} tidak ada`)
    const tests = existsSync(path.join(base, 'tests')) && readdirSync(path.join(base, 'tests')).some((f) => f.endsWith('.test.ts'))
    if (!tests) fail(`layers/${l}: belum ada test`)
  }
  const source = (dir) =>
    readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? source(path.join(dir, e.name)) : e.name.endsWith('.rs') ? [readFileSync(path.join(dir, e.name), 'utf8')] : []))
  for (const c of dirs('src-tauri/crates')) {
    const base = path.join(root, 'src-tauri/crates', c)
    for (const f of ['README.md', 'src/lib.rs']) if (!existsSync(path.join(base, f))) fail(`crates/${c}: ${f} tidak ada`)
    const code = ['src', 'tests'].filter((d) => existsSync(path.join(base, d))).flatMap((d) => source(path.join(base, d)))
    if (!code.some((s) => /#\[(tokio::)?test/.test(s))) fail(`crates/${c}: belum ada test`)
  }
}

async function checkCycles() {
  const { output } = await cruise(['layers', 'app/src'], {
    doNotFollow: { path: 'node_modules' },
    exclude: { path: '(/tests/|generated/|node_modules)' },
    tsPreCompilationDeps: false,
    ruleSet: { forbidden: [{ name: 'no-circular', severity: 'error', from: {}, to: { circular: true } }] },
    validate: true,
    tsConfig: { fileName: 'tsconfig.json' },
  }, { extensions: ['.ts', '.vue', '.json'] }, { tsConfig: extractTSConfig(path.join(root, 'tsconfig.json')) })
  const crossLayer = output.modules.some((m) => m.source.startsWith('layers/sync/') && m.dependencies.some((d) => d.resolved === 'layers/core/index.ts'))
  if (!crossLayer) fail('pemeriksaan siklus tidak mengenali #layers/*')
  for (const v of output.summary.violations) fail(`siklus: ${v.from} -> ${v.to}`)
  if (output.summary.totalCruised < 40) fail(`pemeriksaan siklus hanya melihat ${output.summary.totalCruised} file`)
}

/** Every fixture must be rejected, except those named ok-*. */
async function checkFixtures() {
  const base = 'tests/boundaries-fixtures/'
  const eslint = new ESLint({
    cwd: root,
    ignore: false,
    overrideConfigFile: true,
    overrideConfig: [
      {
        files: ['**/*.{ts,vue}'],
        languageOptions: { parser: ts.parser },
        plugins: { boundaries },
        settings: moduleSettings(base),
        rules: moduleRules,
      },
      { files: ['**/*.vue'], languageOptions: { parser: vueParser, parserOptions: { parser: ts.parser } } },
    ],
  })
  const results = await eslint.lintFiles([`${base}**/*.{ts,vue}`])
  let rejected = 0
  for (const r of results) {
    const name = path.relative(path.join(root, base), r.filePath).replaceAll('\\', '/')
    const file = path.basename(name)
    const fatal = r.messages.find((m) => m.fatal)
    if (fatal) fail(`fixture ${name}: ${fatal.message}`)
    if (file.startsWith('bad-')) {
      if (r.errorCount === 0) fail(`fixture ${name}: pelanggaran TIDAK ditolak`)
      else rejected++
    } else if (file.startsWith('ok-') && r.errorCount > 0) {
      fail(`fixture ${name}: import sah ditolak: ${r.messages[0].message}`)
    }
  }
  if (rejected < 10) fail(`hanya ${rejected} fixture pelanggaran yang diuji`)
  const fakeCrates = checkCrates([
    { name: 'angonan-core', dependencies: [{ name: 'angonan-adb', kind: null }] },
    { name: 'angonan-stream', dependencies: [{ name: 'angonan-control', kind: null }, { name: 'tauri', kind: null }] },
    { name: 'angonan-groups', dependencies: [{ name: 'angonan-core', kind: null }, { name: 'angonan-storage', kind: 'dev' }] },
    { name: 'angonan-adb', dependencies: [{ name: 'angonan-testkit', kind: null }] },
  ])
  if (fakeCrates.length < 4 || fakeCrates.some((m) => m.includes('angonan-groups'))) fail(`aturan crate tidak bekerja: ${fakeCrates}`)
  return rejected
}

/** Commands are callable only when build.rs grants them. */
function checkPermissions() {
  const granted = new Set()
  for (const [, plugin, list] of readFileSync(path.join(root, 'src-tauri/app/build.rs'), 'utf8').matchAll(/\(\s*"([\w-]+)",\s*&\[([^\]]*)\]/g)) {
    for (const [, c] of list.matchAll(/"(\w+)"/g)) granted.add(`${plugin}|${c}`)
  }
  const used = new Set()
  for (const l of dirs('layers')) {
    const dir = path.join(root, 'layers', l, 'generated')
    if (!existsSync(dir)) continue
    for (const f of readdirSync(dir)) for (const [, c] of readFileSync(path.join(dir, f), 'utf8').matchAll(/"plugin:([\w-]+\|\w+)"/g)) used.add(c)
  }
  if (used.size < 20) fail(`hanya ${used.size} command ditemukan di bindings`)
  for (const c of used) if (!granted.has(c)) fail(`command ${c} belum diizinkan di src-tauri/app/build.rs`)
  for (const c of granted) if (!used.has(c)) fail(`build.rs mengizinkan command yang tidak ada: ${c}`)
}

checkCrates(cargoPackages()).forEach(fail)
checkPermissions()
checkFiles()
await checkCycles()
const rejected = await checkFixtures()

if (problems.length) {
  console.error(problems.map((p) => `✖ ${p}`).join('\n'))
  process.exit(1)
}
console.log(`Batas modul utuh. ${rejected} pelanggaran contoh ditolak sebagaimana mestinya.`)
