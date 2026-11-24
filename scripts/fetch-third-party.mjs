// Downloads the pinned scrcpy-server and platform-tools into third_party/bin.
import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '..')
const manifest = JSON.parse(readFileSync(path.join(root, 'third_party/manifest.json'), 'utf8'))
const bin = path.join(root, 'third_party/bin')
const stamp = path.join(bin, '.stamp')
const wanted = JSON.stringify(manifest) + process.platform

async function download({ url, sha256 }) {
  const res = await fetch(url)
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`)
  const data = Buffer.from(await res.arrayBuffer())
  const got = createHash('sha256').update(data).digest('hex')
  if (got !== sha256) throw new Error(`${url}: SHA-256 ${got}, expected ${sha256}`)
  return data
}

if (existsSync(stamp) && readFileSync(stamp, 'utf8') === wanted) {
  console.log('third_party/bin is up to date')
} else {
  rmSync(bin, { recursive: true, force: true })
  mkdirSync(bin, { recursive: true })
  writeFileSync(path.join(bin, 'scrcpy-server.jar'), await download(manifest.scrcpyServer))
  const tools = manifest.platformTools[process.platform]
  const tmp = mkdtempSync(path.join(tmpdir(), 'angonan-'))
  const zip = path.join(tmp, 'tools.zip')
  writeFileSync(zip, await download(tools))
  if (process.platform === 'win32') {
    // Windows ships bsdtar, which reads zip files.
    execFileSync(path.join(process.env.SystemRoot, 'System32', 'tar.exe'), ['-xf', zip, '-C', tmp])
  } else {
    execFileSync('unzip', ['-q', zip, '-d', tmp])
  }
  for (const f of tools.files) {
    copyFileSync(path.join(tmp, 'platform-tools', f), path.join(bin, f))
    if (f === 'adb') chmodSync(path.join(bin, f), 0o755)
  }
  rmSync(tmp, { recursive: true, force: true })
  writeFileSync(stamp, wanted)
  console.log('third_party/bin ready')
}
