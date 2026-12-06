import { describe, expect, it } from 'vitest'
import type { Settings } from '#layers/core'
import { invalidFields, NUMBER_FIELDS, readNumber, writeNumber } from '../src/draft'
import en from '../locales/en.json'
import id from '../locales/id.json'

const settings = (): Settings => ({
  language: 'id',
  adb: { port: 5037, path: null },
  screenOffUsb: true,
  performance: {
    thumb: { maxSize: 360, maxFps: 15, bitRate: 400_000 },
    full: { maxSize: 1920, maxFps: 60, bitRate: 8_000_000 },
    maxConcurrentStarts: 8, warmSeconds: 5, decoderWorkers: 3,
  },
})

describe('settings draft', () => {
  it('reads and writes nested numbers', () => {
    const s = settings()
    writeNumber(s, ['performance', 'thumb', 'maxFps'], 24)
    expect(s.performance.thumb.maxFps).toBe(24)
    expect(readNumber(s, ['adb', 'port'])).toBe(5037)
  })
  it('finds invalid values, including an emptied field', () => {
    const s = settings()
    expect(invalidFields(s)).toEqual([])
    writeNumber(s, ['performance', 'decoderWorkers'], 99)
    writeNumber(s, ['adb', 'port'], NaN)
    expect(invalidFields(s).map((f) => f.path.at(-1))).toEqual(['decoderWorkers', 'port'])
  })
  it('has a label for every field in both languages', () => {
    for (const f of NUMBER_FIELDS) {
      expect(id.field).toHaveProperty(f.path.at(-1)!)
      expect(en.field).toHaveProperty(f.path.at(-1)!)
    }
  })
})
