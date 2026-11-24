// Starts the app against a fake adb server and connects to its WebView2.
import { chromium } from 'playwright-core'
import { execSync, spawn } from 'node:child_process'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '..')

/** WebView2 on a fresh machine may not open its debugging port at the first start. */
export async function launch(options) {
  try {
    return await start(options)
  } catch (e) {
    console.warn(`retry: ${e.message}`)
    await new Promise((r) => setTimeout(r, 3000))
    return start(options)
  }
}

async function start({ exe, devices, adbPort, cdpPort }) {
  const fake = spawn(path.join(root, 'src-tauri/target/release/fake-adb.exe'), [String(adbPort), String(devices)])
  // A space and a dot, like many Windows user names.
  const data = mkdtempSync(path.join(tmpdir(), 'angonan e2e. '))
  const app = spawn(exe, [], {
    env: {
      ...process.env,
      ANGONAN_ADB_PORT: String(adbPort),
      ANGONAN_DATA_DIR: data,
      WEBVIEW2_USER_DATA_FOLDER: path.join(data, 'wv'),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${cdpPort} --remote-allow-origins=*`,
    },
  })
  let output = ''
  let exit = null
  app.stdout.on('data', (d) => (output += d))
  app.stderr.on('data', (d) => (output += d))
  app.on('error', (e) => (output += e))
  app.on('exit', (code) => (exit = code))
  const stop = () => {
    app.kill()
    fake.kill()
  }
  let lastError
  for (let i = 0; i < 90; i++) {
    try {
      const browser = await chromium.connectOverCDP(`http://127.0.0.1:${cdpPort}`)
      const context = browser.contexts()[0]
      for (let k = 0; k < 60; k++) {
        const page = context.pages().find((p) => p.url().includes('tauri.localhost'))
        if (page) return { browser, context, page, fake, data, stop }
        await new Promise((r) => setTimeout(r, 250))
      }
      lastError = new Error(`no app page: ${context.pages().map((p) => p.url())}`)
      break
    } catch (e) {
      lastError = e
    }
    if (exit !== null) break
    await new Promise((r) => setTimeout(r, 500))
  }
  let processes = ''
  if (process.platform === 'win32') processes = execSync('tasklist').toString().split('\n').filter((l) => /angonan|msedgewebview2|fake-adb|WerFault/i.test(l)).join('\n')
  stop()
  throw new Error(`app did not start (exit ${exit})\n${String(lastError).slice(0, 400)}\n--- output\n${output.slice(-2000)}\n--- processes\n${processes}`)
}
