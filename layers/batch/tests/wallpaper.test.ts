import { describe, expect, it } from 'vitest'
import { breakLines, defaultPlateSettings, fitTitle, PALETTES, platesFor, sequence, THEMES } from '../src/wallpaper'

/** Every character one unit wide. */
const chars = (s: string): number => s.length

describe('sequence', () => {
  it('pads to the digits asked for, or to the longest number', () => {
    expect(sequence(3, 1, 2)).toEqual(['01', '02', '03'])
    expect(sequence(3, 99, 2)).toEqual(['099', '100', '101'])
    expect(sequence(2, 7, 1)).toEqual(['7', '8'])
    expect(sequence(0, 1, 2)).toEqual([])
  })
})

describe('breakLines', () => {
  it('balances lines at spaces', () => {
    expect(breakLines('Kasir Depan Lantai Dua', chars, 2)).toEqual(['Kasir Depan', 'Lantai Dua'])
    expect(breakLines('Gudang', chars, 3)).toEqual(['Gudang'])
    expect(breakLines('  a   b ', chars, 1)).toEqual(['a b'])
  })
})

describe('fitTitle', () => {
  it('fills the width with a short number and stops at the largest size', () => {
    expect(fitTitle('07', chars, 100, 1000, 40)).toEqual({ lines: ['07'], size: 40 })
    expect(fitTitle('07', chars, 100, 1000, 999).size).toBe(50)
  })
  it('wraps long names when that makes them clearly larger', () => {
    const fit = fitTitle('Kasir Depan Lantai Dua', chars, 100, 1000, 999)
    expect(fit.lines.length).toBeGreaterThan(1)
    expect(fit.size).toBeGreaterThan(100 / 22)
  })
  it('stays on one line when there is no height for more', () => {
    expect(fitTitle('Kasir Depan', chars, 110, 8, 999).lines).toEqual(['Kasir Depan'])
  })
})

describe('platesFor', () => {
  const devices = [
    { id: 'A1', name: 'Kasir', model: 'Galaxy A15', android: '14' },
    { id: 'B2', name: 'Gudang', model: null, android: null },
  ]
  it('numbers devices in order and shows where each stands', () => {
    const plates = platesFor(devices, { ...defaultPlateSettings(), start: 9 })
    expect(plates.map((p) => [p.kicker, p.title, p.index])).toEqual([
      ['HP', '09', '09 / 10'],
      ['HP', '10', '10 / 10'],
    ])
    expect(plates[0]!.details).toEqual(['Galaxy A15', 'A1', 'Android 14'])
    expect(plates[1]!.details).toEqual(['B2'])
  })
  it('uses own names, falling back to the device name', () => {
    const plates = platesFor(devices, { ...defaultPlateSettings(), mode: 'custom', custom: { A1: ' Kasir 1 ', B2: '  ' } })
    expect(plates.map((p) => [p.title, p.index])).toEqual([
      ['Kasir 1', ''],
      ['Gudang', ''],
    ])
  })
})

describe('palettes', () => {
  /** WCAG relative luminance contrast. */
  const contrast = (a: string, b: string): number => {
    const lum = (hex: string): number => {
      const [r, g, bl] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
      return 0.2126 * r! + 0.7152 * g! + 0.0722 * bl!
    }
    const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m)
    return (x! + 0.05) / (y! + 0.05)
  }
  it('keep the name and the facts readable on every theme', () => {
    for (const th of THEMES) {
      const p = PALETTES[th]
      expect(contrast(p.text, p.background), th).toBeGreaterThan(12)
      expect(contrast(p.muted, p.background), th).toBeGreaterThan(4.5)
      expect(contrast(p.accent, p.background), th).toBeGreaterThan(3)
    }
  })
})
