import { computed, shallowReactive, shallowRef, type ComputedRef } from 'vue'
import type { Device } from '../generated/devices'

type NameSource = (id: string) => string | undefined
export interface DeviceSet {
  id: number
  name: string
}
type Filter = (device: Device) => boolean

// Other layers may name devices or narrow the list; this layer does not know who.
export const nameSource = shallowRef<NameSource>(() => undefined)
export const filters = shallowReactive(new Map<string, Filter>())

/** Reactive source of display names, e.g. aliases. */
export function registerDeviceNames(source: NameSource): void {
  nameSource.value = source
}

const setSource = shallowRef<() => DeviceSet[]>(() => [])

/** Reactive source of named device sets, e.g. groups. */
export function registerDeviceSets(source: () => DeviceSet[]): void {
  setSource.value = source
}

export function useDeviceSets(): ComputedRef<DeviceSet[]> {
  return computed(() => setSource.value())
}

/** Reactive filter on the visible list. Returns its removal. */
export function registerDeviceFilter(id: string, filter: Filter): () => void {
  filters.set(id, filter)
  return () => {
    filters.delete(id)
  }
}
