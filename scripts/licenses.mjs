// Writes THIRD_PARTY_LICENSES.md from what is really shipped.
import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { root } from './modules.mjs'

const manifest = JSON.parse(readFileSync(path.join(root, 'third_party/manifest.json'), 'utf8'))
const tree = execFileSync('cargo', ['tree', '--manifest-path', path.join(root, 'src-tauri/Cargo.toml'), '-p', 'angonan-app', '-e', 'normal', '--target', 'x86_64-pc-windows-msvc', '--prefix', 'none', '--color', 'never', '--format', '{p}|{l}'], { maxBuffer: 64 << 20 }).toString()
const crates = [...new Set(tree.split('\n').map((l) => l.replace(/ \((\*|proc-macro|\/.*?|[A-Z]:.*?)\)/g, '').trim()).filter((l) => l && !l.startsWith('angonan')))].sort()

const SHIPPED = ['vue', 'vue-router', 'nuxt', 'pinia', '@pinia/nuxt', 'vue-i18n', '@tanstack/vue-virtual', '@tanstack/virtual-core', '@tauri-apps/api', '@tauri-apps/plugin-dialog', '@tauri-apps/plugin-opener', 'codemirror', '@codemirror/lang-javascript', '@codemirror/theme-one-dark', '@codemirror/state', '@codemirror/view', '@codemirror/language', '@codemirror/commands', '@codemirror/autocomplete', '@codemirror/search', '@codemirror/lint', '@fontsource-variable/space-grotesk', '@fontsource-variable/inter', '@fontsource-variable/jetbrains-mono']
const npm = SHIPPED.map((name) => {
  const dir = path.join(root, 'node_modules', name)
  const { version, license } = JSON.parse(readFileSync(path.join(dir, 'package.json'), 'utf8'))
  const file = readdirSync(dir).find((f) => /^licen[cs]e/i.test(f))
  return { name, version, license, text: file ? readFileSync(path.join(dir, file), 'utf8').trim() : null }
})
const apache = readFileSync(path.join(root, 'third_party/licenses/scrcpy-LICENSE.txt'), 'utf8').trim()
const block = (t) => '```text\n' + t.replace(/\r/g, '') + '\n```'

const out = `# Lisensi pihak ketiga

Dibuat otomatis oleh \`pnpm licenses:update\`. Angonan menyertakan komponen berikut.

## scrcpy-server ${manifest.scrcpyServer.version}

Copyright (C) 2018 Genymobile, Copyright (C) 2018-2026 Romain Vimont. Apache License 2.0.
Sumber: https://github.com/Genymobile/scrcpy. Biner dipakai tanpa perubahan.

${block(apache)}

## Android SDK Platform-Tools ${manifest.platformTools.version} (adb)

Copyright (C) The Android Open Source Project. Apache License 2.0.
Pemberitahuan lengkap ada di \`bin/NOTICE.txt\` yang ikut dipasang.

## Paket JavaScript dan font

${npm.map((p) => `### ${p.name} ${p.version} (${p.license})\n\n${p.text ? block(p.text) : 'Lihat paketnya di npm.'}`).join('\n\n')}

## Crate Rust

| Crate | Lisensi |
|---|---|
${crates.map((c) => { const [p, l] = c.split('|'); return `| ${p} | ${l} |` }).join('\n')}
`
const file = path.join(root, 'THIRD_PARTY_LICENSES.md')
if (process.argv.includes('--check')) {
  const have = existsSync(file) ? readFileSync(file, 'utf8').replace(/\r/g, '').split('\n') : []
  const want = out.split('\n')
  const differing = [...want.filter((l) => !have.includes(l)).map((l) => `+ ${l}`), ...have.filter((l) => !want.includes(l)).map((l) => `- ${l}`)]
  if (differing.length) {
    console.error('THIRD_PARTY_LICENSES.md sudah usang. Jalankan: pnpm licenses:update')
    console.error(differing.slice(0, 20).join('\n'))
    process.exit(1)
  }
} else {
  writeFileSync(file, out)
  console.log(`${npm.length} paket npm, ${crates.length} crate`)
}
