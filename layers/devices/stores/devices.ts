import { createRevisioned, onTauri, reportError } from '#layers/core'
import { defineStore } from 'pinia'
import { computed, effectScope, ref, shallowRef, watch } from 'vue'
import { commands, events, type AdbStatus, type Device, type DevicesChanged, type DeviceSnapshot, type Transport } from '../generated/devices'
import type { TileSize } from '../src/layout'
import { filters, nameSource } from '../src/registry'

export type Rotation = 0 | 90 | 180 | 270
const ROTATION_KEY = 'devices.rotation'
const SIZE_KEY = 'devices.tileSize'
export const TILE_SIZES: TileSize[] = ['s', 'm', 'l']

function loadRotation(): Record<string, Rotation> {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(ROTATION_KEY) ?? '{}')
    if (!raw || typeof raw !== 'object') return {}
    return Object.fromEntries(Object.entries(raw).filter(([, v]) => v === 90 || v === 180 || v === 270)) as Record<string, Rotation>
  } catch {
    return {}
  }
}

function loadTileSize(): TileSize {
  try {
    return TILE_SIZES.find((s) => s === localStorage.getItem(SIZE_KEY)) ?? 'm'
  } catch {
    return 'm'
  }
}

export const useDevicesStore = defineStore('devices', () => {
  const byId = shallowRef<ReadonlyMap<string, Device>>(new Map())
  const selection = ref<string[]>([])
  const search = ref('')
  /** Only devices on this connection are shown; null shows all. */
  const transport = ref<Transport | null>(null)
  const tileSize = ref<TileSize>(loadTileSize())
  watch(tileSize, (s) => {
    try {
      localStorage.setItem(SIZE_KEY, s)
    } catch {
      // Not saved; it still applies until the app closes.
    }
  })
  const adb = shallowRef<AdbStatus | null>(null)
  const ready = ref(false)
  let anchor: string | null = null
  /** The selection before the last plain click, so that a double click can take it back. */
  let undo: { id: string; at: number; selection: string[]; anchor: string | null } | null = null
  let started = false
  /** Display-only rotation per device, in degrees. The phone itself is not rotated. */
  const rotation = ref<Record<string, Rotation>>(loadRotation())

  function nameOf(id: string): string {
    return nameSource.value(id) ?? byId.value.get(id)?.model ?? id
  }

  const all = computed(() =>
    [...byId.value.values()].sort((a, b) => nameOf(a.id).localeCompare(nameOf(b.id), undefined, { numeric: true }) || a.id.localeCompare(b.id)),
  )
  const visible = computed(() => {
    const q = search.value.trim().toLowerCase()
    return all.value.filter(
      (d) =>
        (!transport.value || d.transport === transport.value) &&
        [...filters.values()].every((f) => f(d)) &&
        (!q || [nameOf(d.id), d.id, d.model ?? '', d.manufacturer ?? '', ...d.sims].some((s) => s.toLowerCase().includes(q))),
    )
  })
  const onlineCount = computed(() => all.value.filter((d) => d.state === 'online').length)
  const selected = computed(() => new Set(selection.value))
  /** Selected devices that can receive actions, in selection order. */
  const selectedOnline = computed(() => selection.value.filter((id) => byId.value.get(id)?.state === 'online'))

  function keepSelection(): void {
    const next = selection.value.filter((id) => byId.value.has(id))
    if (next.length !== selection.value.length) selection.value = next
  }

  const revisioned = createRevisioned<DeviceSnapshot, DevicesChanged>({
    load: () => commands.list(),
    reset: (s) => {
      byId.value = new Map(s.devices.map((d) => [d.id, d]))
      ready.value = true
      keepSelection()
    },
    apply: (c) => {
      const next = new Map(byId.value)
      for (const id of c.removed) next.delete(id)
      for (const d of c.upserted) next.set(d.id, d)
      byId.value = next
      if (c.removed.length) keepSelection()
    },
    onError: reportError,
  })

  /** Subscribes to the backend. Further calls do nothing. */
  async function start(): Promise<void> {
    if (started) return
    started = true
    try {
      await effectScope(true).run(async () => {
        await Promise.all([
          onTauri(events.deviceListChanged, revisioned.push),
          onTauri(events.adbStatusChanged, (s) => {
            adb.value = s
          }),
        ])
      })
      adb.value = await commands.adbStatus()
      await revisioned.reload()
    } catch (e) {
      started = false
      reportError(e)
    }
  }

  function toggle(id: string, options: { range?: boolean } = {}): void {
    if (options.range && anchor && anchor !== id) {
      const ids = visible.value.map((d) => d.id)
      const [from, to] = [ids.indexOf(anchor), ids.indexOf(id)]
      if (from >= 0 && to >= 0) {
        const range = ids.slice(Math.min(from, to), Math.max(from, to) + 1)
        selection.value = [...new Set([...selection.value, ...range])]
        return
      }
    }
    anchor = id
    selection.value = selected.value.has(id) ? selection.value.filter((s) => s !== id) : [...selection.value, id]
  }

  /** Selection by mouse, as in a file manager. `range` and `addRange` start at the last picked. */
  function pick(id: string, mode: 'only' | 'toggle' | 'range' | 'addRange'): void {
    if ((mode === 'range' || mode === 'addRange') && anchor && byId.value.has(anchor)) {
      const ids = visible.value.map((d) => d.id)
      const [from, to] = [ids.indexOf(anchor), ids.indexOf(id)]
      if (from >= 0 && to >= 0) {
        const range = ids.slice(Math.min(from, to), Math.max(from, to) + 1)
        selection.value = mode === 'range' ? range : [...new Set([...selection.value, ...range])]
        return
      }
    }
    if (mode === 'toggle') return toggle(id)
    if (mode === 'only') undo = { id, at: Date.now(), selection: selection.value, anchor }
    anchor = id
    if (mode === 'only' || mode === 'range') selection.value = [id]
    else selection.value = [...new Set([...selection.value, id])]
  }

  /** A double click opens a device without changing what is selected. */
  function keepSelectionOnOpen(id: string): void {
    if (undo?.id === id && Date.now() - undo.at < 1000) {
      selection.value = undo.selection
      anchor = undo.anchor
    }
    undo = null
  }

  function rotate(id: string): void {
    const next = (((rotation.value[id] ?? 0) + 90) % 360) as Rotation
    const rest = { ...rotation.value }
    delete rest[id]
    rotation.value = next ? { ...rest, [id]: next } : rest
    try {
      localStorage.setItem(ROTATION_KEY, JSON.stringify(rotation.value))
    } catch {
      // Not saved; it still applies until the app closes.
    }
  }

  function select(ids: string[]): void {
    selection.value = [...new Set(ids)].filter((id) => byId.value.has(id))
  }

  function selectVisible(): void {
    select(visible.value.filter((d) => d.state === 'online').map((d) => d.id))
  }

  function clearSelection(): void {
    selection.value = []
    anchor = null
  }

  async function refresh(id: string): Promise<void> {
    try {
      await commands.refresh(id)
    } catch (e) {
      reportError(e)
    }
  }

  async function restartAdb(): Promise<void> {
    try {
      adb.value = await commands.restartAdb()
    } catch (e) {
      reportError(e)
    }
  }

  return {
    adb, all, byId, onlineCount, ready, rotation, search, selected, selectedOnline, selection, tileSize, transport, visible,
    clearSelection, keepSelectionOnOpen, nameOf, pick, refresh, restartAdb, rotate, select, selectVisible, start, toggle,
  }
})
