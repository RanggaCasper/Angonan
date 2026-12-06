import type { Component } from 'vue'

/**
 * Events between layers. Each layer adds its own by declaration merging:
 * `declare module '#layers/core' { interface AppEvents { 'x:y': Payload } }`
 */
export interface AppEvents {
  'core:error': { message: string; detail?: string }
  'core:notice': { message: string; kind?: 'info' | 'success' | 'warning' }
}

/**
 * Extension points. The owner of a slot declares what it accepts:
 * `declare module '#layers/core' { interface AppSlots { 'x.y': { component: Component } } }`
 */
export interface AppSlots {
  /** Entries of the main navigation. */
  'app.nav': { to: string; label: () => string }
  /** Routes shown without sidebar and navigation. */
  'app.bareRoute': { path: string }
  /** Top of the sidebar, under the logo. */
  'app.status': { component: Component }
  /** Page-specific part of the sidebar, shown while `path` is the current route. */
  'app.sidebar': { component: Component; path: string }
  /** Components that live as long as the window (dialogs, listeners). */
  'app.overlay': { component: Component }
}

export { appVersion, openExternal } from './src/app'
export { emit, on, useBus } from './src/bus'
export { contribute, contributionsOf, type Contribution } from './src/contributions'
export { default as SlotOutlet } from './components/SlotOutlet.vue'
export { errorText, reportError, toAppError } from './src/errors'
export { pickFile, pickFolder } from './src/files'
export { i18n, registerMessages, setLocale, useT, type Locale } from './src/i18n'
export { isModuleEnabled, loadModules } from './src/modules'
export { RealtimeSocket, realtimeEndpoint, setRealtimeEndpoint, type SocketStatus } from './src/realtime'
export { createRevisioned } from './src/revisioned'
export { initSettings, saveSettings, useSettings } from './src/settings'
export { isTauri, onTauri } from './src/tauri'
export { commands as appCommands } from './generated/shell-app'
export type { AppError, DeviceId, RealtimeEndpoint } from './generated/shell-app'
export type { PerformanceSettings, Settings, VideoProfile } from './generated/settings'
