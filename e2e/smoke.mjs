// Starts a build (any module combination) with fake phones and checks that it works
// and shows exactly the parts of the enabled modules. node e2e/smoke.mjs [angonan.exe]
import { chromium } from 'playwright-core'
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { readModules, root } from '../scripts/modules.mjs'

const modules = readModules()
const exe = process.argv[2] ?? path.join(root, 'src-tauri/target/debug/angonan.exe')
const data = mkdtempSync(path.join(tmpdir(), 'angonan smoke. '))
const fake = spawn(path.join(root, 'src-tauri/target/release/fake-adb.exe'), ['5633', '12'])
const app = spawn(exe, [], {
  env: { ...process.env, ANGONAN_ADB_PORT: '5633', ANGONAN_DATA_DIR: data, WEBVIEW2_USER_DATA_FOLDER: path.join(data, 'wv'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9366 --remote-allow-origins=*' },
})
let code = 1
let browser
try {
  for (let i = 0; i < 80 && !browser; i++) {
    browser = await chromium.connectOverCDP('http://127.0.0.1:9366').catch(() => null)
    if (!browser) await new Promise((r) => setTimeout(r, 500))
  }
  assert(browser, 'app did not start')
  const page = browser.contexts()[0].pages()[0]
  page.setDefaultTimeout(15000)
  const errors = []
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()))
  page.on('pageerror', (e) => errors.push(String(e)))
  await page.getByText('10 / 12 online').waitFor()
  await page.waitForTimeout(3000)
  const has = async (sel) => (await page.locator(sel).count()) > 0
  assert.equal(await has('article.tile canvas'), modules.mirror, 'thumbnails')
  assert.equal(await has('.panel h2'), modules.groups, 'groups panel')
  assert.equal((await page.getByText('Sinkron: mati').count()) > 0, modules.sync, 'sync toggle')
  const tile = page.locator('article.tile', { hasText: 'Online' }).first()
  await tile.locator('.more').click()
  await page.getByRole('button', { name: 'Tutup' }).click()
  await tile.locator('input').click()
  if (modules.sync) {
    await page.getByRole('button', { name: 'Ketik serentak (1)' }).click()
    assert.equal((await page.getByLabel('Nama template').count()) > 0, modules.templates, 'templates')
    await page.locator('dialog').getByRole('button', { name: 'Tutup' }).click()
  }
  if (modules.mirror) {
    const [win] = await Promise.all([browser.contexts()[0].waitForEvent('page'), tile.locator('.screen').click()])
    await win.locator('canvas').waitFor()
    assert.equal((await win.getByRole('button', { name: 'Beranda' }).count()) > 0, modules.control, 'control buttons')
  }
  await page.getByRole('link', { name: 'Pengaturan' }).click()
  await page.getByRole('heading', { name: 'Pengaturan' }).waitFor()
  assert.equal(await page.locator('.toast.error').count(), 0)
  assert.deepEqual(errors, [])
  console.log(`ok ${JSON.stringify(modules)}`)
  code = 0
} catch (e) {
  console.error(`FAIL ${JSON.stringify(modules)}\n`, e)
} finally {
  await browser?.close().catch(() => {})
  app.kill()
  fake.kill()
}
process.exit(code)
