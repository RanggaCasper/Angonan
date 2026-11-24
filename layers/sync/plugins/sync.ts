import { contribute, isTauri, registerMessages } from '#layers/core'
// Types of the optional control-window slots; no runtime dependency on the layer.
import type {} from '#layers/mirror'
import { defineNuxtPlugin } from '#app'
import type { Pinia } from 'pinia'
import SyncBadge from '../components/SyncBadge.vue'
import SyncBanner from '../components/SyncBanner.vue'
import SyncToolbar from '../components/SyncToolbar.vue'
import WindowSync from '../components/WindowSync.vue'
import en from '../locales/en.json'
import id from '../locales/id.json'
import { useSyncStore } from '../stores/sync'

export default defineNuxtPlugin({
  name: 'layer:sync',
  dependsOn: ['pinia'],
  setup(nuxt) {
    registerMessages('sync', { id, en })
    contribute('devices.toolbar', 'sync', { component: SyncToolbar })
    contribute('devices.banner', 'sync', { component: SyncBanner })
    contribute('devices.tile.badge', 'sync', { component: SyncBadge }, 10)
    contribute('mirror.banner', 'sync', { component: WindowSync })
    if (isTauri()) void useSyncStore(nuxt.$pinia as Pinia).start()
  },
})
