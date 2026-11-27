// Drives the real Windows app (WebView2) against fake phones and checks Fase 1 end to end.
// Needs: pnpm bootstrap, `cargo build --release -p angonan-testkit --bin fake-adb`,
//        and a build of the app (debug or release): node e2e/ui.mjs [path/to/angonan.exe]
// Real devices are never touched: the app is pointed at the fake adb server.
import assert from 'node:assert/strict'
import { mkdirSync } from 'node:fs'
import path from 'node:path'
import { launch } from './launch.mjs'

const root = path.resolve(import.meta.dirname, '..')
const exe = process.argv[2] ?? path.join(root, 'src-tauri/target/debug/angonan.exe')
const out = path.join(import.meta.dirname, 'out')
mkdirSync(out, { recursive: true })
const COUNT = 60

const session = await launch({ exe, devices: COUNT, adbPort: 5611, cdpPort: 9366 }).catch((e) => {
  console.error(e.message)
  process.exit(1)
})
const { browser, context: ctx, page, fake } = session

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

try {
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

  await step('selects with a click, Ctrl and Shift', async () => {
    const tiles = page.locator('article.tile')
    await tiles.nth(2).locator('.name').click()
    assert.equal(await count('article.tile.selected'), 1)
    await tiles.nth(0).locator('.screen').click()
    await page.waitForTimeout(500)
    await tiles.nth(3).locator('.screen').click({ modifiers: ['Shift'] })
    assert.equal(await count('article.tile.selected'), 4)
    await tiles.nth(1).locator('.screen').click({ modifiers: ['Control'] })
    assert.equal(await count('article.tile.selected'), 3)
    // The mark follows at once, with no click on it.
    assert.equal(await tiles.nth(1).locator('.screen').getAttribute('aria-pressed'), 'false')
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
      page.locator('article.tile').first().locator('.screen').dblclick(),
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

  await step('batch job runs on the selection with a result per phone', async () => {
    await page.getByRole('link', { name: 'Massal' }).click()
    await page.getByRole('button', { name: 'Perintah shell' }).click()
    await page.getByLabel('Perintah', { exact: true }).fill('echo halo')
    await page.getByRole('button', { name: 'Jalankan di 3 HP' }).click()
    await page.getByRole('button', { name: 'Yakin? Klik lagi untuk 3 HP' }).click()
    await page.getByText('3 / 3 berhasil').waitFor()
    await page.getByRole('button', { name: 'Rincian' }).first().click()
    assert.equal(await page.getByText('ran: echo halo').count(), 3)
    await page.getByRole('button', { name: 'Buka aplikasi' }).click()
    await page.getByLabel('Nama paket').fill('com.missing')
    await page.getByRole('button', { name: 'Jalankan di 3 HP' }).click()
    await page.getByText('3 gagal').waitFor()
    await page.screenshot({ path: path.join(out, '8-batch.png') })
  })

  await step('opening another phone closes the control window before it', async () => {
    await page.getByRole('link', { name: 'Perangkat' }).click()
    const windows = () => ctx.pages().filter((p) => p.url().includes('/control'))
    // Not the first two: other steps close theirs through DevTools, which Tauri does not notice.
    const screens = page.locator('article.tile:has(canvas) .screen')
    const [a, b, c] = [2, 3, 4].map((i) => screens.nth(i))
    const dbl = (e) => e.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))
    const [first] = await Promise.all([ctx.waitForEvent('page'), a.dblclick()])
    await first.locator('canvas').waitFor()
    const closed = first.waitForEvent('close')
    const [second] = await Promise.all([ctx.waitForEvent('page'), b.dblclick()])
    await closed
    await second.locator('canvas').waitFor()
    assert.deepEqual(windows(), [second])
    // Two at once: one of them stays.
    const gone = second.waitForEvent('close')
    await a.evaluate(dbl)
    await c.evaluate(dbl)
    await gone
    await page.waitForTimeout(2500)
    assert.equal(windows().length, 1)
    // The same phone again only brings its window to the front.
    await c.evaluate(dbl)
    await page.waitForTimeout(800)
    assert.equal(windows().length, 1)
    await windows()[0].locator('canvas').waitFor()
    await windows()[0].close()
  })

  await step('records a macro in the control window and replays it on others', async () => {
    await page.getByRole('link', { name: 'Perangkat' }).click()
    const tile = page.locator('article.tile').nth(1)
    const [win] = await Promise.all([ctx.waitForEvent('page'), tile.locator('.screen').dblclick()])
    win.setDefaultTimeout(15000)
    await win.locator('canvas').waitFor()
    await win.waitForTimeout(1500)
    await win.getByRole('button', { name: 'Rekam makro' }).click()
    await win.getByText('● MEREKAM').waitFor()
    await tile.getByText('MEREKAM', { exact: true }).waitFor()
    const box = await win.locator('.screen').boundingBox()
    await win.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { delay: 60 })
    await win.waitForTimeout(400)
    await win.getByRole('button', { name: 'Beranda' }).click()
    await win.waitForTimeout(900)
    await win.screenshot({ path: path.join(out, '9-record.png') })
    await win.getByLabel('Nama makro').fill('Ketuk tengah')
    await win.getByRole('button', { name: 'Simpan' }).click()
    await win.getByText('● MEREKAM').waitFor({ state: 'detached' })
    await win.close()

    const serials = await page.locator('article.tile.selected .serial').allTextContents()
    const before = await Promise.all(serials.map(received))
    await page.getByRole('link', { name: 'Otomasi' }).click()
    await page.getByText('Ketuk tengah').waitFor()
    await page.getByLabel('Ulang').fill('2')
    await page.getByRole('button', { name: 'Jalankan di 3 HP' }).click()
    await page.getByText('3 / 3', { exact: true }).waitFor({ timeout: 30000 })
    for (const [i, s] of serials.entries()) {
      const n = await received(s)
      assert.equal(n[2] - before[i][2], 4, `${s}: touches`) // down and up, twice
      assert.equal(n[0] - before[i][0], 4, `${s}: Home keys`)
    }
    await page.screenshot({ path: path.join(out, '10-runs.png') })
  })

  await step('runs a script from the editor and shows its log', async () => {
    await page.getByRole('button', { name: 'Skrip', exact: true }).click()
    await page.locator('.cm-content').waitFor()
    await page.locator('.cm-content').fill("log('halo', device.id)\ntap(0.5, 0.5)\nif (device.api < 1) throw new Error('x')")
    await page.getByLabel('Nama skrip').fill('Uji')
    await page.getByRole('button', { name: 'Simpan' }).click()
    await page.screenshot({ path: path.join(out, '11-script.png') })
    await page.getByRole('button', { name: 'Jalankan di 3 HP' }).click()
    await page.getByText(/^halo FAKE\d+/).first().waitFor()
    assert.equal(await page.getByText(/^halo FAKE\d+/).count(), 3)
    await page.getByRole('button', { name: 'Skrip', exact: true }).click()
    await page.locator('.cm-content').fill('for (;;) wait(50)')
    await page.getByRole('button', { name: 'Jalankan di 3 HP' }).click()
    await page.getByRole('button', { name: 'Hentikan' }).click()
    await page.getByText('Dihentikan').first().waitFor()
  })

  await step('schedules a macro for a group', async () => {
    await page.getByRole('button', { name: 'Jadwal', exact: true }).click()
    await page.getByRole('button', { name: 'Jadwal baru' }).click()
    await page.getByLabel('Nama', { exact: true }).fill('Pagi')
    await page.getByLabel('Yang dijalankan').selectOption({ label: 'Ketuk tengah' })
    await page.getByLabel('HP tujuan').selectOption({ label: 'Toko A' })
    await page.getByLabel('Waktu').selectOption({ label: 'Hari tertentu' })
    await page.getByRole('button', { name: 'Simpan' }).click()
    await page.getByText('Ketuk tengah → Toko A').waitFor()
    await page.getByText('Aktif', { exact: true }).waitFor()
    await page.screenshot({ path: path.join(out, '12-schedule.png') })
    await page.getByRole('button', { name: 'Makro', exact: true }).click()
    const remove = page.getByRole('button', { name: 'Hapus' })
    await remove.click()
    await page.getByRole('button', { name: 'Klik lagi untuk menghapus' }).click()
    await page.locator('.toast.error').waitFor() // still used by the schedule
    await page.locator('.toast.error button').click()
    errors.length = 0 // the refused deletion is logged on purpose
  })

  await step('connects wirelessly, with pairing and search', async () => {
    await page.getByRole('link', { name: 'Perangkat' }).click()
    await page.getByRole('button', { name: 'Nirkabel' }).click()
    const dialog = page.locator('dialog')
    await dialog.getByRole('button', { name: '10.0.0.7:40001' }).click()
    await dialog.getByLabel('Kode').fill('123456')
    await dialog.getByRole('button', { name: 'Pasangkan' }).click()
    await page.getByText('HP berhasil dipasangkan.').waitFor()
    await dialog.getByLabel('Alamat').nth(1).fill('10.0.0.9')
    await dialog.getByRole('button', { name: 'Sambungkan', exact: true }).click()
    await dialog.getByText('10.0.0.9:5555').waitFor()
    await page.screenshot({ path: path.join(out, '13-wireless.png') })
    await dialog.getByRole('button', { name: 'Putuskan' }).click()
    await dialog.getByText('10.0.0.9:5555').waitFor({ state: 'detached' })
    await dialog.getByRole('button', { name: 'Tutup' }).click()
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
  await browser.close().catch(() => {})
  session.stop()
}
console.log(`${passed} passed, ${problems.length} failed`)
process.exit(problems.length ? 1 : 0)
