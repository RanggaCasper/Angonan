import { onScopeDispose } from 'vue'
import type { AppEvents } from '../index'

type Handler<K extends keyof AppEvents> = (payload: AppEvents[K]) => void

const handlers = new Map<keyof AppEvents, Set<(payload: never) => void>>()

export function on<K extends keyof AppEvents>(name: K, handler: Handler<K>): () => void {
  const set = handlers.get(name) ?? new Set()
  handlers.set(name, set)
  set.add(handler as (payload: never) => void)
  return () => {
    set.delete(handler as (payload: never) => void)
  }
}

export function emit<K extends keyof AppEvents>(name: K, payload: AppEvents[K]): void {
  for (const handler of [...(handlers.get(name) ?? [])]) {
    try {
      ;(handler as Handler<K>)(payload)
    } catch (e) {
      // One broken module must not stop the others.
      console.error(`handler of ${String(name)} failed`, e)
    }
  }
}

/** Subscribes for the lifetime of the component or effect scope. */
export function useBus<K extends keyof AppEvents>(name: K, handler: Handler<K>): void {
  onScopeDispose(on(name, handler))
}
