import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { useAutomationStore } from '../index'
import type { Run, RunUpdate } from '../generated/automation'
import { EXAMPLES, REFERENCE } from '../src/examples'
import { clockText, emptyTiming, fromTiming, toTiming, type TimingForm } from '../src/timing'
import en from '../locales/en.json'
import id from '../locales/id.json'

const api = vi.hoisted(() => {
  const cbs: Record<string, (p: unknown) => void> = {}
  const event = (name: string) => ({ listen: async (cb: (e: { payload: unknown }) => void) => { cbs[name] = (payload) => cb({ payload }); return () => {} } })
  return {
    cbs,
    commands: {
      recorderState: vi.fn(async () => ({ device: null, steps: 0, durationMs: 0 })), runs: vi.fn(async () => [] as unknown[]), macros: vi.fn(async () => []), scripts: vi.fn(async () => []),
      schedules: vi.fn(async () => []), startRun: vi.fn(), runLog: vi.fn(async () => ['lama']), recordStart: vi.fn(), recordStop: vi.fn(), cancelRun: vi.fn(),
    },
    events: { runUpdated: event('run'), recorderChanged: event('rec'), libraryUpdated: event('lib'), scriptLogged: event('log') },
  }
})
vi.mock('../generated/automation', () => ({ commands: api.commands, events: api.events }))

const run = (id: number): Run => ({ id, name: 'r', loops: 2, status: 'running', startedAt: 1, devices: [{ device: 'A', status: 'running', loopsDone: 0, error: null }, { device: 'B', status: 'running', loopsDone: 0, error: null }] })
const update = (u: Partial<RunUpdate>): RunUpdate => ({ runId: 1, status: 'running', run: null, device: null, ...u })

beforeEach(() => void setActivePinia(createPinia()))

describe('automation store', () => {
  it('follows runs and knows busy devices', async () => {
    const s = useAutomationStore()
    await s.start()
    api.cbs.run!(update({ run: run(1) }))
    expect([...s.busyDevices]).toEqual(['A', 'B'])
    api.cbs.run!(update({ device: { device: 'A', status: 'ok', loopsDone: 2, error: null } }))
    expect([...s.busyDevices]).toEqual(['B'])
    api.cbs.run!(update({ status: 'failed' }))
    expect(s.running).toHaveLength(0)
    expect(s.runs[0]!.status).toBe('failed')
  })

  it('collects log lines per device', async () => {
    const s = useAutomationStore()
    await s.start()
    await s.loadLog(1, 'A')
    api.cbs.log!({ runId: 1, device: 'A', line: 'baru' })
    api.cbs.log!({ runId: 1, device: 'B', line: 'lain' })
    expect(s.logs.get(s.logKey(1, 'A'))).toEqual(['lama', 'baru'])
    expect(s.logs.get(s.logKey(1, 'B'))).toEqual(['lain'])
  })

  it('reloads the library and reports failures', async () => {
    const s = useAutomationStore()
    await s.start()
    api.commands.macros.mockClear()
    api.cbs.lib!({})
    expect(api.commands.macros).toHaveBeenCalledOnce()
    vi.spyOn(console, 'error').mockImplementation(() => {})
    api.commands.recordStop.mockRejectedValue({ code: 'validation', field: 'recording', reason: 'empty' })
    expect(await s.recordStop('x')).toBe(false)
    api.commands.recordStart.mockResolvedValue({})
    expect(await s.recordStart('A')).toBe(true)
  })
})

describe('timing', () => {
  it('builds cron and reads it back', () => {
    const cases: [TimingForm, string][] = [
      [{ ...emptyTiming(), mode: 'daily', time: '07:05' }, '5 7 * * *'],
      [{ ...emptyTiming(), mode: 'weekly', time: '18:30', days: [5, 1] }, '30 18 * * 1,5'],
      [{ ...emptyTiming(), mode: 'every', minutes: 15 }, '*/15 * * * *'],
      [{ ...emptyTiming(), mode: 'cron', expression: '0 9 1 * *' }, '0 9 1 * *'],
    ]
    for (const [form, expression] of cases) {
      const timing = toTiming(form)
      expect(timing).toEqual({ kind: 'cron', expression })
      expect(toTiming(fromTiming(timing!))).toEqual(timing)
      expect(fromTiming(timing!).mode).toBe(form.mode)
    }
  })
  it('round-trips one-time schedules in local time', () => {
    const form = { ...emptyTiming(), mode: 'once' as const, at: '2030-05-06T07:08' }
    expect(fromTiming(toTiming(form)!)).toMatchObject({ mode: 'once', at: '2030-05-06T07:08' })
  })
  it('refuses incomplete forms', () => {
    const f = emptyTiming()
    expect(toTiming({ ...f, mode: 'once', at: '' })).toBeNull()
    expect(toTiming({ ...f, mode: 'weekly', days: [] })).toBeNull()
    expect(toTiming({ ...f, mode: 'every', minutes: 0 })).toBeNull()
    expect(toTiming({ ...f, mode: 'cron', expression: '* *' })).toBeNull()
  })
  it('shows durations', () => expect(clockText(65_400)).toBe('1:05'))
})

describe('texts', () => {
  it('are complete in both languages', () => {
    const keys = (o: object, p = ''): string[] => Object.entries(o).flatMap(([k, v]) => (typeof v === 'object' ? keys(v as object, `${p}${k}.`) : [`${p}${k}`]))
    expect(keys(en)).toEqual(keys(id))
    for (const e of EXAMPLES) expect(id.example).toHaveProperty(e.key)
    for (const [, key] of REFERENCE) expect(id.ref).toHaveProperty(key)
  })
  it('examples are valid JavaScript', () => {
    for (const e of EXAMPLES) expect(() => new Function(e.code), e.key).not.toThrow()
  })
})
