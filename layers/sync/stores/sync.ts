import { onTauri, reportError } from '#layers/core'
import { defineStore } from 'pinia'
import { computed, effectScope, shallowRef } from 'vue'
import { commands, events, type SyncState } from '../generated/sync'

const IDLE: SyncState = { rev: 0, active: false, master: null, targets: [] }

export const useSyncStore = defineStore('sync', () => {
  const state = shallowRef<SyncState>(IDLE)
  let started = false

  const targetById = computed(() => new Map(state.value.targets.map((t) => [t.id, t])))
  const readyCount = computed(() => state.value.targets.filter((t) => t.status === 'ok').length)

  /** Commands and events race; the higher revision wins. */
  function accept(next: SyncState): void {
    if (next.rev >= state.value.rev) state.value = next
  }

  async function start(): Promise<void> {
    if (started) return
    started = true
    try {
      await effectScope(true).run(() => onTauri(events.syncChanged, accept))
      accept(await commands.state())
    } catch (e) {
      started = false
      reportError(e)
    }
  }

  async function run(action: () => Promise<SyncState>): Promise<boolean> {
    try {
      accept(await action())
      return true
    } catch (e) {
      reportError(e)
      return false
    }
  }

  /** The first device becomes the master. */
  function begin(ids: string[]): Promise<boolean> {
    const [master, ...targets] = ids
    if (!master || targets.length === 0) return Promise.resolve(false)
    return run(() => commands.start(master, targets))
  }

  function setMaster(master: string): Promise<boolean> {
    const all = [state.value.master, ...state.value.targets.map((t) => t.id)].filter((id): id is string => id !== null)
    return begin([master, ...all.filter((id) => id !== master)])
  }

  const setTargets = (ids: string[]): Promise<boolean> => run(() => commands.updateTargets(ids))
  const stop = (): Promise<boolean> => run(() => commands.stop())

  return {
    readyCount, state, targetById,
    begin, setMaster, setTargets, start, stop,
  }
})
