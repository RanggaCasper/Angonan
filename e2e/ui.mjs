// Drives the real Windows app (WebView2) against fake phones and checks Fase 1 end to end.
// Needs: pnpm bootstrap, `cargo build --release -p angonan-testkit --bin fake-adb`,
//        and a build of the app (debug or release): node e2e/ui.mjs [path/to/angonan.exe]
// Real devices are never touched: the app is pointed at the fake adb server.
import { chromium } from 'playwright-core'
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { mkdirSync, mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '..')
const exe = process.argv[2] ?? path.join(root, 'src-tauri/target/debug/angonan.exe')
const out = path.join(import.meta.dirname, 'out')
mkdirSync(out, { recursive: true })
const ADB = 5611
const CDP = 9344
const COUNT = 60

const fake = spawn(path.join(root, 'src-tauri/target/release/fake-adb.exe'), [String(ADB), String(COUNT)])
const data = mkdtempSync(path.join(tmpdir(), 'angonan ui. '))
const app = spawn(exe, [], {
  env: {
    ...process.env,
    ANGONAN_ADB_PORT: String(ADB),
    ANGONAN_DATA_DIR: data,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${CDP} --remote-allow-origins=*`,
    WEBVIEW2_USER_DATA_FOLDER: path.join(data, 'wv'),
  },
})

const answers = []
const waiting = []
fake.stdout.on('data', (d) => {
  for (const line of String(d).split('\n').filter((l) => l.startsWith('['))) (waiting.shift() ?? ((l) => answers.push(l)))(JSON.parse(line))
})
/** Control messages a fake phone received, indexed by scrcpy message type. */
function received(serial) {
  return new Promise((resolve) => {
    waiting.push(resolve)
    fake.stdin.write(`${serial}\n`)
  })
}

const problems = []
let passed = 0
async function step(name, fn) {
  try {
    await fn()
    passed++
    console.log(`ok   ${name}`)
  } catch (e) {
    problems.push(name)
    console.log(`FAIL ${name}\n     ${String(e.message).split('\n').slice(0, 4).join('\n     ')}`)
  }
}

let browser
try {
  for (let i = 0; i < 60 && !browser; i++) {
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${CDP}`).catch(() => null)
    if (!browser) await new Promise((r) => setTimeout(r, 500))
  }
  assert(browser, 'app did not open its debugging port')
  const ctx = browser.contexts()[0]
  let page
  for (let i = 0; i < 60 && !page; i++) {
    page = ctx.pages().find((p) => p.url().includes('tauri.localhost'))
    if (!page) await new Promise((r) => setTimeout(r, 250))
  }
  const errors = []
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text().slice(0, 200)))
  page.on('pageerror', (e) => errors.push(String(e)))
  page.setDefaultTimeout(15000)
  const tile = (id) => page.locator('article.tile', { has: page.locator(`.serial[title="${id}"]`) })
  const count = (sel) => page.locator(sel).count()

  await step('lists all devices with state as text', async () => {
    await page.getByText(`${COUNT - 2} / ${COUNT} online`).waitFor()
    await page.getByRole('searchbox').fill('FAKE0004')
    await tile('FAKE0004').getByText('Belum diizinkan').waitFor()
    await page.getByRole('searchbox').fill('FAKE0008')
    await tile('FAKE0008').getByText('Offline').waitFor()
    await page.getByRole('searchbox').fill('')
  })

  await step('thumbnails decode and change', async () => {
    const first = page.locator('article.tile .screen').first()
    await first.locator('canvas').waitFor()
    await page.waitForTimeout(2500)
    const a = await first.screenshot()
    await page.waitForTimeout(700)
    const b = await first.screenshot()
    assert(!a.equals(b), 'picture does not change')
    assert(a.length > 3000, 'picture is empty')
    await page.screenshot({ path: path.join(out, '1-grid.png') })
  })

  await step('only visible tiles are rendered, scrolling swaps streams', async () => {
    assert((await count('article.tile')) < COUNT)
    const before = await page.locator('article.tile .serial').first().textContent()
    await page.locator('.grid').evaluate((e) => e.scrollTo(0, e.scrollHeight))
    await page.waitForTimeout(1500)
    assert.notEqual(await page.locator('article.tile .serial').first().textContent(), before)
    const stats = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('plugin:stream|stats'))
    const live = stats.filter((s) => s.state === 'live').length
    assert(live <= (await count('article.tile .screen canvas')) + 1, `${live} live streams`)
    await page.waitForTimeout(6500)
    const cold = (await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('plugin:stream|stats'))).filter((s) => s.state === 'cold').length
    assert(cold > 0, 'hidden streams did not stop')
    await page.locator('.grid').evaluate((e) => e.scrollTo(0, 0))
  })

  await step('every visible online tile shows video after scrolling and filtering', async () => {
    const search = page.getByRole('searchbox')
    for (let i = 0; i < 4; i++) {
      await search.fill(`FAKE00${i}`)
      await page.waitForTimeout(150 + i * 400)
      await page.locator('.grid').evaluate((e, i) => e.scrollTo(0, i * 700), i)
      await search.fill('')
      await page.waitForTimeout(100)
    }
    await page.locator('.grid').evaluate((e) => e.scrollTo(0, 0))
    await page.waitForFunction(() => document.querySelectorAll('article.tile .note').length === 0, null, { timeout: 6000 })
    await page.waitForFunction(() => [...document.querySelectorAll('.video')].every((v) => v.querySelectorAll('canvas').length === 1), null, { timeout: 3000 })
  })

  await step('creates a group and drags a tile into it', async () => {
    await page.getByPlaceholder('Nama grup baru').fill('Toko A')
    await page.getByRole('button', { name: 'Tambah' }).click()
    const target = page.locator('.panel li', { hasText: 'Toko A' })
    await target.waitFor()
    const source = page.locator('article.tile').first().locator('..')
    const serial = await source.locator('.serial').textContent()
    await source.dragTo(target, { sourcePosition: { x: 60, y: 8 } })
    await target.getByText('1/1').waitFor()
    await target.locator('.item').click()
    await page.waitForFunction((s) => [...document.querySelectorAll('article.tile .serial')].map((e) => e.textContent).join() === s, serial)
    await page.locator('.panel li').first().locator('.item').click()
  })

  await step('sets an alias and a label', async () => {
    await page.getByRole('searchbox').fill('FAKE0003')
    await tile('FAKE0003').locator('.more').click()
    const dialog = page.locator('dialog')
    await dialog.getByLabel('Alias').fill('Kasir 1')
    await dialog.getByLabel('Label').fill('merah')
    await dialog.getByRole('button', { name: 'Simpan' }).click()
    await tile('FAKE0003').getByText('merah').waitFor()
    await page.screenshot({ path: path.join(out, '2-details.png') })
    await dialog.getByRole('button', { name: 'Tutup' }).click()
    await tile('FAKE0003').locator('.name', { hasText: 'Kasir 1' }).waitFor()
    await page.getByRole('searchbox').fill('')
  })

  await step('selects with checkbox, Ctrl and Shift', async () => {
    const tiles = page.locator('article.tile')
    await tiles.nth(0).locator('input').click()
    await tiles.nth(3).locator('.screen').click({ modifiers: ['Shift'] })
    assert.equal(await count('article.tile.selected'), 4)
    await tiles.nth(1).locator('.screen').click({ modifiers: ['Control'] })
    assert.equal(await count('article.tile.selected'), 3)
    const outline = await tiles.nth(0).evaluate((e) => getComputedStyle(e).outline)
    assert.match(outline, /rgb\(182, 240, 60\).*2px/)
  })

  await step('types on all selected with a saved template', async () => {
    await page.getByRole('button', { name: 'Ketik serentak (3)' }).click()
    const dialog = page.locator('dialog')
    await dialog.getByLabel('Teks', { exact: true }).fill('Halo 🙂 dunia')
    await dialog.getByLabel('Nama template').fill('Salam')
    await dialog.getByRole('button', { name: 'Simpan' }).click()
    await dialog.locator('option', { hasText: 'Salam' }).waitFor({ state: 'attached' })
    await dialog.getByRole('button', { name: 'Kirim ke 3 HP' }).click()
    await dialog.getByText('Terkirim ke 3 dari 3 HP').waitFor()
    await page.screenshot({ path: path.join(out, '3-type.png') })
    await dialog.getByRole('button', { name: 'Tutup' }).click()
  })

  await step('sync mode is obvious and shows targets', async () => {
    await page.getByRole('button', { name: 'Sinkron: mati' }).click()
    await page.getByText('MODE SINKRON AKTIF').waitFor()
    await page.getByText('2 dari 2 target siap').waitFor()
    assert.equal(await page.locator('article.tile').getByText('MASTER', { exact: true }).count(), 1)
    assert.equal(await page.locator('article.tile').getByText('TARGET', { exact: true }).count(), 2)
    await page.screenshot({ path: path.join(out, '4-sync.png') })
  })

  let control
  await step('opens the control window of the master', async () => {
    const [popup] = await Promise.all([
      ctx.waitForEvent('page', { timeout: 15000 }),
      page.locator('article.tile').first().locator('.screen').click(),
    ])
    control = popup
    control.setDefaultTimeout(15000)
    control.on('console', (m) => m.type() === 'error' && errors.push(m.text().slice(0, 200)))
    await control.getByText('MASTER: 2 dari 2 target mengikuti').waitFor()
    await control.locator('canvas').waitFor()
    await control.waitForTimeout(2500)
    await control.screenshot({ path: path.join(out, '5-control.png') })
  })

  await step('input on the master reaches the master and all targets', async () => {
    const serials = await page.locator('article.tile.selected .serial').allTextContents()
    const screen = control.locator('.screen')
    const box = await screen.boundingBox()
    await control.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.75)
    await control.mouse.down()
    await control.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.25, { steps: 8 })
    await control.mouse.up()
    await control.keyboard.type('abc')
    await control.mouse.wheel(0, 200)
    await control.getByRole('button', { name: 'Beranda' }).click()
    await control.waitForTimeout(800)
    assert.equal(await control.locator('.toast').count(), 0)
    assert.equal(serials.length, 3)
    for (const s of serials) {
      const n = await received(s)
      assert(n[2] >= 4, `${s}: ${n[2]} touch messages`)
      assert(n[1] >= 1 && n[3] >= 1 && n[0] === 2, `${s}: text/scroll/key ${n}`)
    }
  })

  await step('stops sync from the control window', async () => {
    await control.getByRole('button', { name: 'Hentikan sinkron' }).click()
    await page.getByText('MODE SINKRON AKTIF').waitFor({ state: 'detached' })
  })

  await step('takes a screenshot and shows statistics', async () => {
    await control.getByRole('button', { name: 'Statistik' }).click()
    await control.locator('.stats').getByText(/^\d+×\d+$/).waitFor()
    await control.getByRole('button', { name: 'Putar layar' }).click()
    await control.close()
  })

  await step('tiles still show video after all of this', async () => {
    await page.waitForFunction(() => document.querySelectorAll('article.tile .note').length === 0, null, { timeout: 6000 })
    await page.screenshot({ path: path.join(out, '7-grid-after.png') })
  })

  await step('settings save, validate and switch language', async () => {
    await page.getByRole('link', { name: 'Pengaturan' }).click()
    const fps = page.getByLabel('Frame per detik').first()
    await fps.fill('999')
    assert(await page.getByRole('button', { name: 'Simpan' }).isDisabled())
    await fps.fill('12')
    await page.getByLabel('Bahasa').selectOption('en')
    await page.getByRole('button', { name: 'Simpan' }).click()
    await page.getByRole('heading', { name: 'Settings' }).waitFor()
    await page.screenshot({ path: path.join(out, '6-settings.png') })
    await page.getByRole('link', { name: 'Devices' }).click()
    await page.getByRole('searchbox').fill('kasir')
    await page.getByText('Kasir 1').waitFor()
  })

  await step('no unexpected console errors', async () => {
    assert.deepEqual(errors, [])
  })
} catch (e) {
  problems.push('setup')
  console.log(e)
} finally {
  await browser?.close().catch(() => {})
  app.kill()
  fake.kill()
}
console.log(`${passed} passed, ${problems.length} failed`)
process.exit(problems.length ? 1 : 0)
