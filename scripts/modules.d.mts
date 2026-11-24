export const root: string
export const BASE_LAYERS: string[]
export const MODULE_LAYERS: Record<string, string>
export const CARGO_FEATURES: string[]
export const REQUIRES: Record<string, string[]>
export function readModules(file?: string): Record<string, boolean>
export function enabledLayers(modules?: Record<string, boolean>): string[]
export function cargoFeatures(modules?: Record<string, boolean>): string[]
