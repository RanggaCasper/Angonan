import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import en from '../locales/en.json'
import id from '../locales/id.json'
import { readDraggedDevices, registerDeviceSets, useDeviceSets, registerDeviceFilter, registerDeviceNames, stateTone, useDevicesStore } from '../index'
import { writeDraggedDevices } from '../src/drag'
import { gridLayout } from '../src/layout'
import type { Device, DevicesChanged } from '../generated/devices'

const backend = vi.hoisted(() => ({ list: vi.fn(), push: undefined as undefined | ((c: unknown) => void) }))
vi.mock('../generated/devices', () => ({
  commands: {
    list: backend.list,
    adbStatus: async () => ({ running: true, port: 5037, detail: null }),
    refresh: vi.fn(),
    restartAdb: vi.fn(),
  },
  events: {
    deviceListChanged: {
      listen: async (cb: (e: { payload: unknown }) => void) => {
        backend.push = (payload) => cb({ payload })
        return () => {}
      },
    },
    adbStatusChanged: { listen: async () => () => {} },
  },
}))

const device = (id: string, over: Partial<Device> = {}): Device => ({
  id, model: `Model ${id}`, manufacturer: 'M', androidVersion: '14', apiLevel: 34, sims: [], battery: null, state: 'online', transport: 'usb', ...over,
})
const change = (rev: number, upserted: Device[], removed: string[] = []): DevicesChanged => ({ rev, upserted, removed })

async function started(devices: Device[]) {
  backend.list.mockResolvedValue({ rev: 1, devices })
  const store = useDevicesStore()
  await store.start()
  return store
}

beforeEach(() => {
  setActivePinia(createPinia())
  registerDeviceNames(() => undefined)
  backend.list.mockReset()
})

describe('devices store', () => {
  it('loads once, applies changes and drops removed devices from the selection', async () => {
    const s = await started([device('A'), device('B')])
    await s.start()
    expect(backend.list).toHaveBeenCalledOnce()
    s.select(['A', 'B', 'Z'])
    backend.push!(change(2, [device('C', { state: 'unauthorized' })], ['A']))
    expect(s.all.map((d) => d.id)).toEqual(['B', 'C'])
    expect(s.selection).toEqual(['B'])
    expect(s.onlineCount).toBe(1)
    expect(s.adb?.running).toBe(true)
  })

  it('reloads after a missed event', async () => {
    const s = await started([device('A')])
    backend.list.mockResolvedValue({ rev: 9, devices: [device('X')] })
    backend.push!(change(9, []))
    await vi.waitFor(() => expect(s.all.map((d) => d.id)).toEqual(['X']))
  })

  it('toggles single and ranges over the visible order', async () => {
    const s = await started(['A', 'B', 'C', 'D'].map((i) => device(i)))
    s.toggle('A')
    s.toggle('C', { range: true })
    expect(s.selection).toEqual(['A', 'B', 'C'])
    s.toggle('B')
    expect(s.selection).toEqual(['A', 'C'])
    s.clearSelection()
    expect(s.selection).toEqual([])
  })

  it('picks like a file manager', async () => {
    const s = await started(['A', 'B', 'C', 'D', 'E'].map((i) => device(i)))
    s.pick('B', 'only')
    s.pick('D', 'range')
    expect(s.selection).toEqual(['B', 'C', 'D'])
    s.pick('A', 'range')
    expect(s.selection).toEqual(['A', 'B'])
    s.pick('E', 'toggle')
    s.pick('C', 'toggle')
    expect(s.selection).toEqual(['A', 'B', 'E', 'C'])
    s.pick('E', 'toggle')
    expect(s.selection).toEqual(['A', 'B', 'C'])
    s.pick('D', 'only')
    s.pick('E', 'addRange')
    expect(s.selection).toEqual(['D', 'E'])
    s.pick('A', 'toggle')
    s.pick('B', 'addRange')
    expect(s.selection).toEqual(['D', 'E', 'A', 'B'])
  })

  it('a double click takes back the selection of its first click', async () => {
    const s = await started(['A', 'B', 'C'].map((i) => device(i)))
    s.pick('A', 'only')
    s.pick('B', 'toggle')
    s.pick('C', 'only')
    expect(s.selection).toEqual(['C'])
    s.keepSelectionOnOpen('C')
    expect(s.selection).toEqual(['A', 'B'])
    s.pick('C', 'range')
    expect(s.selection).toEqual(['B', 'C'])
    s.keepSelectionOnOpen('C')
    expect(s.selection).toEqual(['B', 'C'])
  })

  it('rotates the view a quarter at a time and remembers it', async () => {
    const s = await started([device('A')])
    expect(s.rotation.A).toBeUndefined()
    for (const turn of [90, 180, 270]) {
      s.rotate('A')
      expect(s.rotation.A).toBe(turn)
    }
    expect(JSON.parse(localStorage.getItem('devices.rotation') ?? '')).toEqual({ A: 270 })
    s.rotate('A')
    expect(s.rotation.A).toBeUndefined()
    expect(localStorage.getItem('devices.rotation')).toBe('{}')
  })

  it('select all takes visible online devices only', async () => {
    const s = await started([device('A'), device('B', { state: 'offline' }), device('C')])
    s.search = 'model c'
    s.selectVisible()
    expect(s.selection).toEqual(['C'])
    s.search = ''
    s.selectVisible()
    expect(s.selectedOnline).toEqual(['A', 'C'])
  })

  it('uses names and filters of other layers, sorted naturally', async () => {
    const s = await started([device('A'), device('B'), device('C')])
    const names = ref<Record<string, string>>({ A: 'HP 10', B: 'HP 2' })
    registerDeviceNames((id) => names.value[id])
    expect(s.all.map((d) => d.id)).toEqual(['B', 'A', 'C'])
    names.value = { A: 'HP 1', B: 'HP 2' }
    expect(s.all.map((d) => d.id)).toEqual(['A', 'B', 'C'])
    const off = registerDeviceFilter('t', (d) => d.id === 'B')
    expect(s.visible.map((d) => d.id)).toEqual(['B'])
    off()
    expect(s.visible).toHaveLength(3)
  })
})

it('offers named sets of other layers', () => {
  const groups = ref([{ id: 1, name: 'Toko' }])
  registerDeviceSets(() => groups.value)
  const sets = useDeviceSets()
  expect(sets.value).toHaveLength(1)
  groups.value = []
  expect(sets.value).toEqual([])
})

it('translations have the same keys', () => {
  const keys = (o: object, p = ''): string[] => Object.entries(o).flatMap(([k, v]) => (typeof v === 'object' ? keys(v as object, `${p}${k}.`) : [`${p}${k}`]))
  expect(keys(en)).toEqual(keys(id))
})

describe('grid layout', () => {
  it('fits columns and never returns zero', () => {
    expect(gridLayout(0, 5, 'm').columns).toBe(1)
    const l = gridLayout(1000, 11, 'm')
    expect(l.columns).toBe(5)
    expect(l.rows).toBe(3)
    expect(gridLayout(1000, 11, 's').columns).toBeGreaterThan(l.columns)
    expect(gridLayout(1000, 0, 'm').rows).toBe(0)
  })
})

describe('drag and state', () => {
  it('round-trips ids and ignores foreign drops', () => {
    const data = new Map<string, string>()
    const event = { dataTransfer: { setData: (k: string, v: string) => data.set(k, v), getData: (k: string) => data.get(k) ?? '' } } as unknown as DragEvent
    expect(readDraggedDevices(event)).toBeNull()
    writeDraggedDevices(event, ['A', 'B'])
    expect(readDraggedDevices(event)).toEqual(['A', 'B'])
    data.set('application/x-angonan-devices', '{bad')
    expect(readDraggedDevices(event)).toBeNull()
  })
  it('gives each state a tone', () => {
    expect(stateTone('online')).toBe('lime')
    expect(stateTone('offline')).toBe('danger')
  })
})
