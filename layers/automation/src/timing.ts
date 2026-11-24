import type { Timing } from '../generated/automation'

export interface TimingForm {
  mode: 'once' | 'daily' | 'weekly' | 'every' | 'cron'
  /** Value of a datetime-local field. */
  at: string
  /** HH:MM */
  time: string
  /** 0 is Sunday. */
  days: number[]
  minutes: number
  expression: string
}

export const emptyTiming = (): TimingForm => ({ mode: 'daily', at: '', time: '09:00', days: [1, 2, 3, 4, 5], minutes: 30, expression: '0 9 * * *' })

/** Schedule timing of a form, or null while something is missing. */
export function toTiming(f: TimingForm): Timing | null {
  if (f.mode === 'once') {
    const at = new Date(f.at).getTime()
    return Number.isFinite(at) ? { kind: 'once', at } : null
  }
  const cron = (expression: string): Timing => ({ kind: 'cron', expression })
  const clock = /^(\d{1,2}):(\d{2})$/.exec(f.time)
  switch (f.mode) {
    case 'daily':
      return clock ? cron(`${Number(clock[2])} ${Number(clock[1])} * * *`) : null
    case 'weekly':
      return clock && f.days.length ? cron(`${Number(clock[2])} ${Number(clock[1])} * * ${[...f.days].sort().join(',')}`) : null
    case 'every':
      return Number.isInteger(f.minutes) && f.minutes >= 1 && f.minutes <= 59 ? cron(`*/${f.minutes} * * * *`) : null
    case 'cron':
      return f.expression.trim().split(/\s+/).length === 5 ? cron(f.expression.trim()) : null
  }
}

/** Form for an existing schedule. */
export function fromTiming(t: Timing): TimingForm {
  const f = emptyTiming()
  if (t.kind === 'once') {
    const d = new Date((t.at ?? 0) - new Date(t.at ?? 0).getTimezoneOffset() * 60_000)
    return { ...f, mode: 'once', at: d.toISOString().slice(0, 16) }
  }
  f.expression = t.expression
  const time = (h: string, m: string): string => `${h.padStart(2, '0')}:${m.padStart(2, '0')}`
  let m = /^(\d+) (\d+) \* \* \*$/.exec(t.expression)
  if (m) return { ...f, mode: 'daily', time: time(m[2]!, m[1]!) }
  m = /^(\d+) (\d+) \* \* ([0-6](?:,[0-6])*)$/.exec(t.expression)
  if (m) return { ...f, mode: 'weekly', time: time(m[2]!, m[1]!), days: m[3]!.split(',').map(Number) }
  m = /^\*\/(\d+) \* \* \* \*$/.exec(t.expression)
  if (m) return { ...f, mode: 'every', minutes: Number(m[1]) }
  return { ...f, mode: 'cron' }
}

export function clockText(ms: number): string {
  const s = Math.round(ms / 1000)
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
}
