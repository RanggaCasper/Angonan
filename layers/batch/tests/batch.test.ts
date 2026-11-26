import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { useBatchStore } from '../index'
import type { Job, JobUpdate, Task } from '../generated/batch'
import { APP_FILES, detailOf, emptyForm, KINDS, toSpec } from '../src/form'
import { countTasks } from '../stores/batch'
import en from '../locales/en.json'
import id from '../locales/id.json'

const api = vi.hoisted(() => ({ list: vi.fn(), start: vi.fn(), cancel: vi.fn(), emit: undefined as undefined | ((u: unknown) => void) }))
vi.mock('../generated/batch', () => ({
  commands: api,
  events: { jobUpdated: { listen: async (cb: (e: { payload: unknown }) => void) => { api.emit = (payload) => cb({ payload }); return () => {} } } },
}))

const task = (device: string, status: Task['status'], progress: number | null = null): Task => ({ device, status, progress, output: '', error: null })
const job = (jobId: number, tasks: Task[]): Job => ({ id: jobId, spec: { kind: 'shell', command: 'id' }, state: 'running', startedAt: 1, tasks })
const update = (u: Partial<JobUpdate>): JobUpdate => ({ jobId: 1, state: 'running', job: null, task: null, ...u })

beforeEach(() => {
  setActivePinia(createPinia())
  api.list.mockReset().mockResolvedValue([])
})

describe('batch store', () => {
  it('follows progress and keeps finished tasks finished', async () => {
    const s = useBatchStore()
    await s.start()
    api.emit!(update({ job: job(1, [task('A', 'queued'), task('B', 'queued')]) }))
    api.emit!(update({ task: task('A', 'running', 40) }))
    expect(s.jobs[0]!.tasks[0]!.progress).toBe(40)
    expect(s.running).toBe(1)
    api.emit!(update({ task: task('A', 'ok') }))
    api.emit!(update({ task: task('A', 'running', 100) }))
    expect(s.jobs[0]!.tasks[0]!.status).toBe('ok')
    api.emit!(update({ state: 'done' }))
    api.emit!(update({ state: 'running', task: task('B', 'failed') }))
    expect(s.jobs[0]!.state).toBe('done')
    expect(s.jobs[0]!.tasks[1]!.status).toBe('failed')
  })

  it('does not list a job twice when the answer and the event both arrive', async () => {
    const s = useBatchStore()
    await s.start()
    api.start.mockImplementation(async () => {
      api.emit!(update({ job: job(1, [task('A', 'ok')]) }))
      return job(1, [task('A', 'queued')])
    })
    await s.run({ kind: 'shell', command: 'id' }, ['A'], 4)
    expect(s.jobs).toHaveLength(1)
    expect(s.jobs[0]!.tasks[0]!.status).toBe('ok')
  })

  it('reports refused jobs', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    api.start.mockRejectedValue({ code: 'validation', field: 'package', reason: 'x' })
    expect(await useBatchStore().run({ kind: 'launch', package: '?' }, ['A'], 4)).toBeNull()
  })
})

describe('form', () => {
  it('builds a job for every kind once it is complete', () => {
    for (const kind of KINDS) {
      expect(toSpec({ ...emptyForm(), kind, remoteDir: '' }), kind).toBeNull()
      const full = { ...emptyForm(), kind, path: 'C:\\x\\a.apk', package: ' com.a ', remote: '/sdcard/f', localDir: 'D:\\', command: 'id' }
      const spec = toSpec(full)
      expect(spec?.kind).toBe(kind)
      expect(detailOf(spec!).length).toBeGreaterThan(0)
    }
    expect(toSpec({ ...emptyForm(), kind: 'launch', package: ' com.a ' })).toEqual({ kind: 'launch', package: 'com.a' })
  })
  it('installs archives of split APKs like a plain APK', () => {
    for (const ext of APP_FILES) {
      const path = `D:\app.${ext}`
      expect(toSpec({ ...emptyForm(), path })).toEqual({ kind: 'installApk', path, grant: false })
    }
    expect(APP_FILES).toContain('xapk')
  })
  it('counts', () => {
    expect(countTasks([task('A', 'ok'), task('B', 'failed'), task('C', 'running'), task('D', 'cancelled')])).toEqual({ total: 4, done: 3, ok: 1, failed: 1 })
  })
})

it('translations have the same keys', () => {
  const keys = (o: object, p = ''): string[] => Object.entries(o).flatMap(([k, v]) => (typeof v === 'object' ? keys(v as object, `${p}${k}.`) : [`${p}${k}`]))
  expect(keys(en)).toEqual(keys(id))
})
