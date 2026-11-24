import { afterEach, expect, it, vi } from 'vitest'
import { cargoFeatures, enabledLayers, readModules } from '../modules.mjs'

afterEach(() => void vi.unstubAllEnvs())
const read = (m: object) => {
  vi.stubEnv('ANGONAN_MODULES', JSON.stringify(m))
  return readModules()
}

it('rejects combinations that cannot work', () => {
  expect(() => read({ sync: true, control: false })).toThrow(/membutuhkan "control"/)
  expect(() => read({ control: true, mirror: false })).toThrow(/membutuhkan "mirror"/)
  expect(() => read({ api: true })).toThrow(/belum tersedia/)
  expect(() => read({ automation: true })).toThrow(/membutuhkan "control"/)
  expect(() => read({ typo: true })).toThrow(/tidak dikenal/)
})

it('derives layers and cargo features', () => {
  const m = read({ mirror: true, control: false, sync: false, templates: true, groups: true })
  expect(enabledLayers(m)).toEqual(['core', 'ui', 'devices', 'settings', 'mirror', 'groups'])
  expect(cargoFeatures(m)).toEqual(['mirror', 'templates', 'groups'])
  expect(enabledLayers(read({}))).toEqual(['core', 'ui', 'devices', 'settings'])
})

it('accepts the checked-in configuration', () => {
  vi.stubEnv('ANGONAN_MODULES', undefined as unknown as string)
  expect(() => readModules()).not.toThrow()
})
