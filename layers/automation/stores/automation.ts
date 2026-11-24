import { onTauri, reportError } from '#layers/core'
import { defineStore } from 'pinia'
import { computed, effectScope, shallowReactive, shallowRef } from 'vue'
import {
  commands, events, type MacroInfo, type RecorderState, type Run, type RunSpec, type RunUpdate, type Schedule, type ScheduleSpec, type Script,
} from '../generated/automation'

const LOG_LINES = 500

export const useAutomationStore = defineStore('automation', () => {
  const recorder = shallowRef<RecorderState>({ device: null, steps: 0, durationMs: 0 })
  const macros = shallowRef<MacroInfo[]>([])
  const scripts = shallowRef<Script[]>([])
  const schedules = shallowRef<Schedule[]>([])
  /** Newest first. */
  const runs = shallowRef<Run[]>([])
  const logs = shallowReactive(new Map<string, string[]>())
  let started = false

  const running = computed(() => runs.value.filter((r) => r.status === 'running'))
  const busyDevices = computed(() => new Set(running.value.flatMap((r) => r.devices.filter((d) => d.status === 'running').map((d) => d.device))))
  const logKey = (runId: number, device: string): string => `${runId}/${device}`

  function apply(u: RunUpdate): void {
    const known = runs.value.find((r) => r.id === u.runId)
    if (!known) {
      if (u.run) runs.value = [u.run, ...runs.value].sort((a, b) => b.id - a.id)
      return
    }
    const device = u.device
    const next: Run = {
      ...known,
      status: known.status === 'running' ? u.status : known.status,
      devices: device ? known.devices.map((d) => (d.device === device.device ? device : d)) : known.devices,
    }
    runs.value = runs.value.map((r) => (r.id === next.id ? next : r))
  }

  async function reload(): Promise<void> {
    try {
      ;[macros.value, scripts.value, schedules.value] = await Promise.all([commands.macros(), commands.scripts(), commands.schedules()])
    } catch (e) {
      reportError(e)
    }
  }

  async function start(): Promise<void> {
    if (started) return
    started = true
    try {
      await effectScope(true).run(() =>
        Promise.all([
          onTauri(events.runUpdated, apply),
          onTauri(events.recorderChanged, (s) => {
            recorder.value = s
          }),
          onTauri(events.libraryUpdated, () => void reload()),
          onTauri(events.scriptLogged, (l) => {
            const key = logKey(l.runId, l.device)
            logs.set(key, [...(logs.get(key) ?? []), l.line].slice(-LOG_LINES))
          }),
        ]),
      )
      ;[recorder.value, runs.value] = await Promise.all([commands.recorderState(), commands.runs()])
    } catch (e) {
      started = false
      reportError(e)
      return
    }
    await reload()
  }

  async function attempt<T>(action: () => Promise<T>): Promise<T | undefined> {
    try {
      return await action()
    } catch (e) {
      reportError(e)
      return undefined
    }
  }
  const ok = async (action: () => Promise<unknown>): Promise<boolean> => (await attempt(async () => (await action(), true))) === true

  async function run(spec: RunSpec): Promise<Run | undefined> {
    const r = await attempt(() => commands.startRun(spec))
    if (r) apply({ runId: r.id, status: r.status, run: r, device: null })
    return r
  }

  async function loadLog(runId: number, device: string): Promise<void> {
    const lines = await attempt(() => commands.runLog(runId, device))
    if (lines) logs.set(logKey(runId, device), lines)
  }

  return {
    busyDevices, logs, macros, recorder, running, runs, schedules, scripts,
    loadLog, logKey, run, start,
    cancelRun: (id: number) => ok(() => commands.cancelRun(id)),
    recordStart: (id: string) => ok(() => commands.recordStart(id)),
    /** Without a name the recording is discarded. */
    recordStop: (name: string | null) => ok(() => commands.recordStop(name)),
    renameMacro: (id: number, name: string) => ok(() => commands.renameMacro(id, name)),
    removeMacro: (id: number) => ok(() => commands.removeMacro(id)),
    saveScript: (id: number | null, name: string, code: string) => attempt(() => commands.saveScript(id, name, code)),
    removeScript: (id: number) => ok(() => commands.removeScript(id)),
    saveSchedule: (id: number | null, spec: ScheduleSpec) => ok(() => commands.saveSchedule(id, spec)),
    removeSchedule: (id: number) => ok(() => commands.removeSchedule(id)),
  }
})
