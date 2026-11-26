import { onTauri, reportError } from '#layers/core'
import { defineStore } from 'pinia'
import { computed, effectScope, shallowRef } from 'vue'
import { commands, events, type Job, type JobSpec, type JobUpdate, type Task, type WallpaperImage, type WallpaperScreens } from '../generated/batch'

export interface JobCounts {
  total: number
  done: number
  ok: number
  failed: number
}

export function countTasks(tasks: Task[]): JobCounts {
  const of = (s: Task['status']): number => tasks.filter((t) => t.status === s).length
  const waiting = of('queued') + of('running')
  return { total: tasks.length, done: tasks.length - waiting, ok: of('ok'), failed: of('failed') }
}

export const useBatchStore = defineStore('batch', () => {
  /** Newest first. */
  const jobs = shallowRef<Job[]>([])
  const running = computed(() => jobs.value.filter((j) => j.state === 'running').length)
  let started = false

  function apply(u: JobUpdate): void {
    const known = jobs.value.find((j) => j.id === u.jobId)
    if (!known) {
      if (u.job) jobs.value = [u.job, ...jobs.value].sort((a, b) => b.id - a.id)
      return
    }
    const task = u.task
    const next: Job = {
      ...known,
      // Progress of a task may arrive after the job ended.
      state: known.state === 'running' ? u.state : known.state,
      tasks: task ? known.tasks.map((t) => (t.device === task.device && !stale(t, task) ? task : t)) : known.tasks,
    }
    jobs.value = jobs.value.map((j) => (j.id === next.id ? next : j))
  }

  /** A finished task never goes back to running. */
  function stale(current: Task, next: Task): boolean {
    return current.status !== 'queued' && current.status !== 'running' && (next.status === 'running' || next.status === 'queued')
  }

  async function start(): Promise<void> {
    if (started) return
    started = true
    try {
      await effectScope(true).run(() => onTauri(events.jobUpdated, apply))
      jobs.value = await commands.list()
    } catch (e) {
      started = false
      reportError(e)
    }
  }

  async function run(spec: JobSpec, targets: string[], concurrency: number): Promise<Job | null> {
    try {
      const job = await commands.start(spec, targets, concurrency)
      apply({ jobId: job.id, state: job.state, job, task: null })
      return job
    } catch (e) {
      reportError(e)
      return null
    }
  }

  async function runWallpaper(images: WallpaperImage[], screens: WallpaperScreens, concurrency: number): Promise<Job | null> {
    try {
      const job = await commands.startWallpaper(images, screens, concurrency)
      apply({ jobId: job.id, state: job.state, job, task: null })
      return job
    } catch (e) {
      reportError(e)
      return null
    }
  }

  async function cancel(jobId: number): Promise<void> {
    try {
      await commands.cancel(jobId)
    } catch (e) {
      reportError(e)
    }
  }

  return { jobs, running, cancel, run, runWallpaper, start }
})
