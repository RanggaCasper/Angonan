import { shallowReactive, shallowRef } from 'vue'
import type { Device } from '../generated/devices'

type NameSource = (id: string) => string | undefined
type Filter = (device: Device) => boolean

// Other layers may name devices or narrow the list; this layer does not know who.
export const nameSource = shallowRef<NameSource>(() => undefined)
export const filters = shallowReactive(new Map<string, Filter>())

/** Reactive source of display names, e.g. aliases. */
export function registerDeviceNames(source: NameSource): void {
  nameSource.value = source
}

/** Reactive filter on the visible list. Returns its removal. */
export function registerDeviceFilter(id: string, filter: Filter): () => void {
  filters.set(id, filter)
  return () => {
    filters.delete(id)
  }
}
