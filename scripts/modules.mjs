// Single reading of angonan.modules.json for the frontend build, cargo features and checks.
import { readFileSync } from 'node:fs'
import path from 'node:path'

export const root = path.resolve(import.meta.dirname, '..')

/** Frontend layers that every build contains, in load order. */
export const BASE_LAYERS = ['core', 'ui', 'devices', 'settings']
/** Optional module -> frontend layer. */
export const MODULE_LAYERS = { mirror: 'mirror', sync: 'sync', groups: 'groups', batch: 'batch', automation: 'automation' }
/** Optional modules that are cargo features of angonan-app. */
export const CARGO_FEATURES = ['mirror', 'control', 'sync', 'templates', 'groups', 'batch', 'automation']
/** Module -> modules it needs. */
export const REQUIRES = { control: ['mirror'], sync: ['control'], automation: ['control'] }
const FUTURE = ['api']

export function readModules(file = path.join(root, 'angonan.modules.json')) {
  const modules = JSON.parse(process.env.ANGONAN_MODULES ?? readFileSync(file, 'utf8'))
  for (const [name, on] of Object.entries(modules)) {
    if (![...CARGO_FEATURES, ...FUTURE].includes(name)) throw new Error(`angonan.modules.json: modul tidak dikenal "${name}"`)
    if (on && FUTURE.includes(name)) throw new Error(`angonan.modules.json: modul "${name}" belum tersedia`)
    for (const need of on ? (REQUIRES[name] ?? []) : []) {
      if (!modules[need]) throw new Error(`angonan.modules.json: "${name}" membutuhkan "${need}"`)
    }
  }
  return modules
}

export function enabledLayers(modules = readModules()) {
  return [...BASE_LAYERS, ...Object.entries(MODULE_LAYERS).filter(([m]) => modules[m]).map(([, l]) => l)]
}

export function cargoFeatures(modules = readModules()) {
  return CARGO_FEATURES.filter((f) => modules[f])
}
