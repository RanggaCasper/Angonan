import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { useGroupsStore } from '../index'
import { parseLabels } from '../src/labels'
import id from '../locales/id.json'
import en from '../locales/en.json'

const api = vi.hoisted(() => ({
  snapshot: vi.fn(), create: vi.fn(), rename: vi.fn(), remove: vi.fn(), reorder: vi.fn(),
  assign: vi.fn(), unassign: vi.fn(), setAlias: vi.fn(), setLabels: vi.fn(),
  emit: undefined as undefined | ((e: unknown) => void),
}))
vi.mock('../generated/groups', () => ({
  commands: api,
  events: { groupsUpdated: { listen: async (cb: (e: { payload: unknown }) => void) => { api.emit = (payload) => cb({ payload }); return () => {} } } },
}))

const snap = (rev: number, names: string[], members: string[] = []) => ({
  rev, groups: names.map((name, i) => ({ id: i + 1, name, members })), tags: [{ id: 'A', alias: 'Kasir', labels: ['merah'] }],
})

beforeEach(() => {
  setActivePinia(createPinia())
  for (const f of Object.values(api)) if (vi.isMockFunction(f)) f.mockReset()
  api.snapshot.mockResolvedValue(snap(1, ['X', 'Y'], ['A']))
})

describe('groups store', () => {
  it('loads and exposes alias and labels', async () => {
    const s = useGroupsStore()
    await s.start()
    expect(s.aliasOf('A')).toBe('Kasir')
    expect(s.aliasOf('Z')).toBeUndefined()
    expect(s.labelsOf('A')).toEqual(['merah'])
    expect(s.labelsOf('Z')).toEqual([])
  })

  it('filters by the active group and recovers when it disappears', async () => {
    const s = useGroupsStore()
    await s.start()
    expect(s.activeMembers).toBeNull()
    s.activeId = 2
    expect([...s.activeMembers!]).toEqual(['A'])
    api.remove.mockResolvedValue(snap(2, ['X']))
    await s.remove(2)
    expect(s.activeId).toBeNull()
  })

  it('reloads for newer changes from other windows only', async () => {
    const s = useGroupsStore()
    await s.start()
    api.emit!({ rev: 1 })
    expect(api.snapshot).toHaveBeenCalledOnce()
    api.snapshot.mockResolvedValue(snap(2, ['Baru']))
    api.emit!({ rev: 2 })
    await vi.waitFor(() => expect(s.groups[0]!.name).toBe('Baru'))
  })

  it('ignores an answer that is older than what is shown', async () => {
    const s = useGroupsStore()
    await s.start()
    api.create.mockResolvedValue(snap(5, ['Z']))
    await s.create('Z')
    api.assign.mockResolvedValue(snap(4, ['alt']))
    await s.assign(1, ['A'])
    expect(s.groups[0]!.name).toBe('Z')
  })

  it('moves within bounds', async () => {
    const s = useGroupsStore()
    await s.start()
    expect(await s.move(1, -1)).toBe(false)
    api.reorder.mockResolvedValue(snap(2, ['Y', 'X']))
    await s.move(1, 1)
    expect(api.reorder).toHaveBeenCalledWith([2, 1])
  })
})

describe('labels', () => {
  it('are trimmed and unique regardless of case', () => {
    expect(parseLabels(' merah, Merah ,, lantai 2 ')).toEqual(['merah', 'lantai 2'])
    expect(parseLabels('')).toEqual([])
  })
})

describe('translations', () => {
  it('have the same keys', () => {
    expect(Object.keys(en)).toEqual(Object.keys(id))
  })
})
