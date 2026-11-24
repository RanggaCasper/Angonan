import { onScopeDispose } from 'vue'

/** False in a plain browser (`pnpm dev:web`), where no backend exists. */
export function isTauri(): boolean {
  return '__TAURI_INTERNALS__' in globalThis
}

type Listen<T> = (cb: (event: { payload: T }) => void) => Promise<() => void>

/** Listens to a generated event until the current scope ends. */
export function onTauri<T>(event: { listen: Listen<T> }, handler: (payload: T) => void): Promise<void> {
  let stopped = false
  let stop: (() => void) | undefined
  onScopeDispose(() => {
    stopped = true
    stop?.()
  }, true)
  return event
    .listen((e) => {
      handler(e.payload)
    })
    .then((unlisten) => {
      if (stopped) unlisten()
      else stop = unlisten
    })
}
