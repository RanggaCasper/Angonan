import { describe, expect, it } from 'vitest'
import { findUpdate, isNewer, RELEASES_PAGE } from '../src/update'
import en from '../locales/en.json'
import id from '../locales/id.json'

const reply = (status: number, body: unknown = {}): typeof fetch =>
  (async () => new Response(JSON.stringify(body), { status })) as typeof fetch

describe('update check', () => {
  it('compares versions', () => {
    expect(isNewer('v0.2.0', '0.1.0')).toBe(true)
    expect(isNewer('0.1.10', '0.1.9')).toBe(true)
    expect(isNewer('1.0.0', '0.99.99')).toBe(true)
    expect(isNewer('v0.1.0', '0.1.0')).toBe(false)
    expect(isNewer('0.0.9', '0.1.0')).toBe(false)
    expect(isNewer('0.2.0-beta.1', '0.1.0')).toBe(true)
    expect(isNewer('0.2.0', '0.2.0-beta.1')).toBe(true)
    expect(isNewer('0.2.0-beta.1', '0.2.0')).toBe(false)
    expect(isNewer('nightly', '0.1.0')).toBe(false)
  })

  it('reports a newer release with its page', async () => {
    const url = `${RELEASES_PAGE}/tag/v0.2.0`
    const r = await findUpdate('0.1.0', reply(200, { tag_name: 'v0.2.0', html_url: url, name: 'Angonan 0.2.0' }))
    expect(r).toEqual({ version: '0.2.0', url, name: 'Angonan 0.2.0' })
  })

  it('ignores the same or an older release, and having none yet', async () => {
    expect(await findUpdate('0.2.0', reply(200, { tag_name: 'v0.2.0' }))).toBeNull()
    expect(await findUpdate('0.2.0', reply(200, { tag_name: 'v0.1.0' }))).toBeNull()
    expect(await findUpdate('0.1.0', reply(404))).toBeNull()
  })

  it('never links outside the release pages', async () => {
    const r = await findUpdate('0.1.0', reply(200, { tag_name: 'v0.2.0', html_url: 'https://evil.example/x' }))
    expect(r?.url).toBe(`${RELEASES_PAGE}/latest`)
  })

  it('fails on other errors so a manual check can say so', async () => {
    await expect(findUpdate('0.1.0', reply(403))).rejects.toThrow('403')
  })

  it('has every text in both languages', () => {
    expect(Object.keys(id.update.state)).toEqual(Object.keys(en.update.state))
    expect(Object.keys(id.update)).toEqual(Object.keys(en.update))
  })
})
