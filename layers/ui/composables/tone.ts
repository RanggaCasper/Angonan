export type Tone = 'lime' | 'teal' | 'beacon' | 'danger' | 'muted'

export const toneColor: Record<Tone, string> = {
  lime: 'var(--lime)',
  teal: 'var(--teal)',
  beacon: 'var(--beacon)',
  danger: 'var(--danger)',
  muted: 'var(--text-2)',
}
