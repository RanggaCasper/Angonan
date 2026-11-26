// Builds src-tauri/crates/batch/android/wallpaper.jar from Wallpaper.java. The jar is committed,
// so only someone changing the Java source needs this. Needs JDK 11+ (JAVA_HOME or PATH) and the
// Android SDK (ANDROID_HOME) with a platform and build-tools.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { root } from './modules.mjs'

const sdk = process.env.ANDROID_HOME ?? process.env.ANDROID_SDK_ROOT
if (!sdk) throw new Error('ANDROID_HOME is not set')
const newest = (dir) => readdirSync(dir).sort((a, b) => a.localeCompare(b, undefined, { numeric: true })).at(-1)
const platform = path.join(sdk, 'platforms', newest(path.join(sdk, 'platforms')), 'android.jar')
const d8 = path.join(sdk, 'build-tools', newest(path.join(sdk, 'build-tools')), 'lib', 'd8.jar')
const java = (tool) => (process.env.JAVA_HOME ? path.join(process.env.JAVA_HOME, 'bin', tool) : tool)
for (const f of [platform, d8]) if (!existsSync(f)) throw new Error(`missing ${f}`)

const dir = path.join(root, 'src-tauri/crates/batch/android')
const out = mkdtempSync(path.join(tmpdir(), 'angonan-wallpaper-'))
try {
  execFileSync(java('javac'), ['-nowarn', '--release', '8', '-cp', platform, '-d', out, path.join(dir, 'Wallpaper.java')], { stdio: 'inherit' })
  const classes = readdirSync(path.join(out, 'id/angonan')).map((f) => path.join(out, 'id/angonan', f))
  // d8.bat breaks on paths with spaces; the jar does not.
  execFileSync(java('java'), ['-cp', d8, 'com.android.tools.r8.D8', '--release', '--min-api', '23', '--lib', platform, '--output', path.join(dir, 'wallpaper.jar'), ...classes], { stdio: 'inherit' })
  console.log(`wrote ${path.relative(root, path.join(dir, 'wallpaper.jar'))}`)
} finally {
  rmSync(out, { recursive: true, force: true })
}
