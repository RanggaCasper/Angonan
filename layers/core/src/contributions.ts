import { computed, shallowReactive, type ComputedRef } from 'vue'
import type { AppSlots } from '../index'

export type SlotName = keyof AppSlots

export type Contribution<K extends keyof AppSlots> = AppSlots[K] & { id: string; order: number }

const slots = shallowReactive(new Map<keyof AppSlots, Contribution<keyof AppSlots>[]>())

/** Adds to a slot. The same id replaces its earlier contribution. */
export function contribute<K extends keyof AppSlots>(slot: K, id: string, value: AppSlots[K], order = 100): () => void {
  const entry = { ...value, id, order } as Contribution<keyof AppSlots>
  const others = (slots.get(slot) ?? []).filter((c) => c.id !== id)
  slots.set(slot, [...others, entry].sort((a, b) => a.order - b.order))
  return () => {
    slots.set(slot, (slots.get(slot) ?? []).filter((c) => c !== entry))
  }
}

export function contributionsOf<K extends keyof AppSlots>(slot: K): ComputedRef<Contribution<K>[]> {
  return computed(() => (slots.get(slot) ?? []) as unknown as Contribution<K>[])
}
