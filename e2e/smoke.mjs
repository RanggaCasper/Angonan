// Starts a build (any module combination) with fake phones and checks that it works
// and shows exactly the parts of the enabled modules. node e2e/smoke.mjs [angonan.exe]
import assert from 'node:assert/strict'
import path from 'node:path'
import { readModules, root } from '../scripts/modules.mjs'
import { launch } from './launch.mjs'

const modules = readModules()
const exe = process.argv[2] ?? path.join(root, 'src-tauri/target/debug/angonan.exe')
let code = 1
let session
try {
  session = await launch({ exe, devices: 12, adbPort: 5633, cdpPort: 9366 })
  const { browser, page } = session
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
  const link = (name) => page.getByRole('link', { name })
  assert.equal((await link('Massal').count()) > 0, modules.batch, 'batch page')
  assert.equal((await link('Otomasi').count()) > 0, modules.automation, 'automation page')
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
    assert.equal((await win.getByRole('button', { name: 'Rekam makro' }).count()) > 0, modules.automation, 'record button')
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
  await session?.browser.close().catch(() => {})
  session?.stop()
}
process.exit(code)
