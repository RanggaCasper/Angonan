import type { Component } from 'vue'

declare module '#layers/core' {
  interface AppSlots {
    /** Toolbar of the control window. Receives `id`. */
    'mirror.toolbar': { component: Component }
    /** Above the screen in the control window. Receives `id`. */
    'mirror.banner': { component: Component }
  }
}

export { default as VideoCanvas } from './components/VideoCanvas.vue'
export { useMirrorStore } from './stores/mirror'
export type { StreamLifecycle, StreamState, StreamStats } from './generated/stream'
