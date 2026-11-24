// Builds and smoke-tests the app with optional modules turned off.
import { spawnSync } from 'node:child_process'
import path from 'node:path'
import { CARGO_FEATURES, REQUIRES, root } from './modules.mjs'

const all = Object.fromEntries(CARGO_FEATURES.map((m) => [m, true]))
const without = (off) => {
  const m = { ...all, [off]: false }
  // Whatever needs a disabled module goes too.
  for (let changed = true; changed; ) {
    changed = false
    for (const [name, needs] of Object.entries(REQUIRES)) {
      if (m[name] && needs.some((n) => !m[n])) {
        m[name] = false
        changed = true
      }
    }
  }
  return m
}
const combos = [...CARGO_FEATURES.map(without), Object.fromEntries(CARGO_FEATURES.map((m) => [m, false]))]
const unique = [...new Map(combos.map((c) => [JSON.stringify(c), c])).values()]

let failed = 0
for (const modules of unique) {
  const env = { ...process.env, ANGONAN_MODULES: JSON.stringify(modules) }
  const run = (...args) => spawnSync(process.execPath, args, { cwd: root, env, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8' })
  const build = run(path.join(root, 'scripts/tauri.mjs'), 'build', '--debug', '--no-bundle')
  const result = build.status === 0 ? run(path.join(root, 'e2e/smoke.mjs')) : build
  if (result.status === 0) console.log(result.stdout.trim())
  else {
    failed++
    console.error(`FAIL ${JSON.stringify(modules)}\n${result.stdout.slice(-1500)}\n${result.stderr.slice(-1500)}`)
  }
}
console.log(`${unique.length - failed} dari ${unique.length} kombinasi modul jalan`)
process.exit(failed ? 1 : 0)
