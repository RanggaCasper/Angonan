// CPU and memory of the real app while it shows fake phones (simulation of the PC side).
// node e2e/perf.mjs [path/to/angonan.exe]
import { chromium } from 'playwright-core'
import { execSync, spawn } from 'node:child_process'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '..')
const exe = process.argv[2] ?? path.join(root, 'src-tauri/target/release/angonan.exe')
const CDP = 9355

/** CPU seconds and memory of the app and its WebView2 processes. */
function usage(data) {
  const script = `Get-CimInstance Win32_Process -Filter "name='angonan.exe' or name='msedgewebview2.exe'" | Where-Object { $_.Name -eq 'angonan.exe' -or $_.CommandLine -like '*${path.basename(data)}*' } | ForEach-Object { [pscustomobject]@{ n=$_.Name; cpu=($_.KernelModeTime+$_.UserModeTime)/1e7; ws=[int64]$_.WorkingSetSize; pv=[int64]$_.PrivatePageCount } } | ConvertTo-Json -Compress`
  const raw = execSync(`powershell -NoProfile -EncodedCommand ${Buffer.from(script, 'utf16le').toString('base64')}`, { stdio: ['ignore', 'pipe', 'ignore'] }).toString()
  const list = [].concat(JSON.parse(raw || '[]'))
  const sum = (f) => list.reduce((s, p) => s + f(p), 0)
  return { cpu: sum((p) => p.cpu), rust: list.filter((p) => p.n === 'angonan.exe').reduce((s, p) => s + p.cpu, 0), mb: sum((p) => p.pv) / 1e6 }
}

for (const [devices, width, height] of [[20, 1360, 860], [60, 1920, 1080], [60, 2900, 1800], [200, 2900, 1800], [200, 4200, 2900]]) {
  const port = 5700 + Math.floor(Math.random() * 200)
  const fake = spawn(path.join(root, 'src-tauri/target/release/fake-adb.exe'), [String(port), String(devices)])
  const data = mkdtempSync(path.join(tmpdir(), 'angonanperf'))
  const app = spawn(exe, [], { env: { ...process.env, ANGONAN_ADB_PORT: String(port), ANGONAN_DATA_DIR: data, WEBVIEW2_USER_DATA_FOLDER: path.join(data, 'wv'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${CDP} --remote-allow-origins=*` } })
  let browser
  for (let i = 0; i < 60 && !browser; i++) {
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${CDP}`).catch(() => null)
    if (!browser) await new Promise((r) => setTimeout(r, 500))
  }
  const page = browser.contexts()[0].pages()[0]
  await page.setViewportSize({ width, height })
  await page.getByRole('button', { name: 'S', exact: true }).click()
  await page.waitForTimeout(12000)
  const a = usage(data)
  const t = Date.now()
  await page.waitForTimeout(10000)
  const b = usage(data)
  const dt = (Date.now() - t) / 1000
  const stats = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('plugin:stream|stats'))
  const live = stats.filter((s) => s.state === 'live')
  const notes = await page.locator('article.tile .note').count()
  const fps = live.map((s) => s.fps).sort((x, y) => x - y)
  console.log(JSON.stringify({ devices, window: `${width}x${height}`, live: live.length, withoutPicture: notes, fpsMin: +(fps[0] ?? 0).toFixed(1), fpsMedian: +(fps[fps.length >> 1] ?? 0).toFixed(1), dropped: live.reduce((s, x) => s + x.dropped, 0), cpuCores: +((b.cpu - a.cpu) / dt).toFixed(2), cpuRust: +((b.rust - a.rust) / dt).toFixed(2), privateMB: Math.round(b.mb) }))
  await browser.close().catch(() => {})
  app.kill()
  fake.kill()
  await new Promise((r) => setTimeout(r, 2500))
}
