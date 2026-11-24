import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { on, registerMessages } from '#layers/core'
import { useSyncStore } from '../index'
import SyncBadge from '../components/SyncBadge.vue'
import WindowSync from '../components/WindowSync.vue'
import type { SyncState } from '../generated/sync'
import id from '../locales/id.json'
import en from '../locales/en.json'

const api = vi.hoisted(() => ({
  start: vi.fn(), stop: vi.fn(), state: vi.fn(), updateTargets: vi.fn(), typeText: vi.fn(),
  list: vi.fn(), save: vi.fn(), remove: vi.fn(),
  emit: undefined as undefined | ((s: unknown) => void),
}))
vi.mock('../generated/sync', () => ({
  commands: api,
  events: { syncChanged: { listen: async (cb: (e: { payload: unknown }) => void) => { api.emit = (payload) => cb({ payload }); return () => {} } } },
}))
vi.mock('../generated/templates', () => ({ commands: api }))
vi.mock('#layers/devices', () => ({ useDevicesStore: () => ({ nameOf: (i: string) => i, selectedOnline: [] }) }))

const active = (rev: number, over: Partial<SyncState> = {}): SyncState => ({
  rev, active: true, master: 'A', targets: [{ id: 'B', status: 'ok' }, { id: 'C', status: 'noControl' }], ...over,
})

beforeEach(() => {
  setActivePinia(createPinia())
  registerMessages('sync', { id, en })
  for (const f of Object.values(api)) if (vi.isMockFunction(f)) f.mockReset()
  api.state.mockResolvedValue({ rev: 0, active: false, master: null, targets: [] })
})

describe('sync store', () => {
  it('needs a master and at least one target', async () => {
    const s = useSyncStore()
    expect(await s.begin([])).toBe(false)
    expect(await s.begin(['A'])).toBe(false)
    expect(api.start).not.toHaveBeenCalled()
    api.start.mockResolvedValue(active(1))
    expect(await s.begin(['A', 'B', 'C'])).toBe(true)
    expect(api.start).toHaveBeenCalledWith('A', ['B', 'C'])
    expect(s.readyCount).toBe(1)
  })

  it('never goes back to an older revision', async () => {
    const s = useSyncStore()
    await s.start()
    api.emit!(active(5))
    api.emit!(active(4, { active: false }))
    expect(s.state.active).toBe(true)
    api.stop.mockResolvedValue({ rev: 6, active: false, master: null, targets: [] })
    await s.stop()
    expect(s.state.active).toBe(false)
  })

  it('changes the master within the same devices', async () => {
    const s = useSyncStore()
    await s.start()
    api.emit!(active(1))
    api.start.mockResolvedValue(active(2, { master: 'C' }))
    await s.setMaster('C')
    expect(api.start).toHaveBeenCalledWith('C', ['A', 'B'])
  })

  it('reports failed commands and keeps its state', async () => {
    const errors: string[] = []
    const off = on('core:error', (e) => errors.push(e.message))
    vi.spyOn(console, 'error').mockImplementation(() => {})
    api.start.mockRejectedValue({ code: 'deviceNotFound', id: 'A' })
    const s = useSyncStore()
    expect(await s.begin(['A', 'B'])).toBe(false)
    expect(errors[0]).toContain('A')
    expect(s.state.active).toBe(false)
    off()
  })

  it('keeps per-device text results and clears the busy flag on errors', async () => {
    const s = useSyncStore()
    api.typeText.mockResolvedValue([{ id: 'A', status: 'sent', error: null }, { id: 'B', status: 'manualPaste', error: null }])
    await s.typeText(['A', 'B'], 'halo 🙂')
    expect(s.results.map((r) => r.status)).toEqual(['sent', 'manualPaste'])
    vi.spyOn(console, 'error').mockImplementation(() => {})
    api.typeText.mockRejectedValue(new Error('x'))
    await s.typeText(['A'], 'y')
    expect(s.typing).toBe(false)
    expect(s.results).toEqual([])
  })

  it('edits templates', async () => {
    const s = useSyncStore()
    api.save.mockResolvedValue([{ id: 1, name: 'n', body: 'b' }])
    expect(await s.saveTemplate(null, 'n', 'b')).toBe(true)
    expect(s.templates).toHaveLength(1)
    api.remove.mockResolvedValue([])
    await s.removeTemplate(1)
    expect(s.templates).toEqual([])
  })
})

describe('badges', () => {
  it('tell role and problem as text', async () => {
    const s = useSyncStore()
    await s.start()
    api.emit!(active(1, { targets: [{ id: 'B', status: 'rotationMismatch' }] }))
    const text = (i: string) => mount(SyncBadge, { props: { id: i } }).text()
    expect(text('A')).toBe('MASTER')
    expect(text('B')).toBe('ROTASI BEDA')
    expect(text('X')).toBe('')
    expect(mount(WindowSync, { props: { id: 'A' } }).text()).toContain('MASTER')
    expect(mount(WindowSync, { props: { id: 'X' } }).text()).toBe('')
  })
})

describe('translations', () => {
  it('have the same keys', () => {
    const keys = (o: object, p = ''): string[] => Object.entries(o).flatMap(([k, v]) => (typeof v === 'object' ? keys(v as object, `${p}${k}.`) : [`${p}${k}`]))
    expect(keys(en)).toEqual(keys(id))
  })
})
