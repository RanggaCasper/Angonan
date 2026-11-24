import type { Settings } from '#layers/core'

/** Number fields of the form. Limits mirror `Settings::validate`; the backend decides. */
export const NUMBER_FIELDS = [
  { path: ['performance', 'thumb', 'maxSize'], min: 120, max: 4096, step: 8, group: 'thumb' },
  { path: ['performance', 'thumb', 'maxFps'], min: 1, max: 120, step: 1, group: 'thumb' },
  { path: ['performance', 'thumb', 'bitRate'], min: 100_000, max: 50_000_000, step: 50_000, group: 'thumb' },
  { path: ['performance', 'full', 'maxSize'], min: 120, max: 4096, step: 8, group: 'full' },
  { path: ['performance', 'full', 'maxFps'], min: 1, max: 120, step: 1, group: 'full' },
  { path: ['performance', 'full', 'bitRate'], min: 100_000, max: 50_000_000, step: 100_000, group: 'full' },
  { path: ['performance', 'maxConcurrentStarts'], min: 1, max: 64, step: 1, group: 'load' },
  { path: ['performance', 'warmSeconds'], min: 0, max: 300, step: 1, group: 'load' },
  { path: ['performance', 'decoderWorkers'], min: 1, max: 8, step: 1, group: 'load' },
  { path: ['performance', 'maxControlWindows'], min: 1, max: 16, step: 1, group: 'load' },
  { path: ['adb', 'port'], min: 1024, max: 65535, step: 1, group: 'adb' },
] as const

export type NumberField = (typeof NUMBER_FIELDS)[number]

type Tree = { [key: string]: number | Tree }

export function readNumber(settings: Settings, path: readonly string[]): number {
  let node: unknown = settings
  for (const key of path) node = (node as Tree)[key]
  return node as number
}

export function writeNumber(settings: Settings, path: readonly string[], value: number): void {
  let node = settings as unknown as Tree
  for (const key of path.slice(0, -1)) node = node[key] as Tree
  node[path.at(-1)!] = value
}

export function invalidFields(settings: Settings): NumberField[] {
  return NUMBER_FIELDS.filter((f) => {
    const v = readNumber(settings, f.path)
    return !Number.isInteger(v) || v < f.min || v > f.max
  })
}
