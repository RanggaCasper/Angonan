import { appCommands, contribute, isTauri, on, registerMessages, reportError } from '#layers/core'
import { defineNuxtPlugin } from '#app'
import type { Pinia } from 'pinia'
import ScreenOffToggle from '../components/ScreenOffToggle.vue'
import TileMedia from '../components/TileMedia.vue'
import en from '../locales/en.json'
import id from '../locales/id.json'
import { useMirrorStore } from '../stores/mirror'

export default defineNuxtPlugin({
  name: 'layer:mirror',
  dependsOn: ['pinia'],
  setup(nuxt) {
    registerMessages('mirror', { id, en })
    contribute('app.bareRoute', 'mirror', { path: '/control' })
    contribute('devices.tile.media', 'mirror', { component: TileMedia })
    contribute('devices.toolbar', 'screenOff', { component: ScreenOffToggle }, 5)
    on('devices:open', (e) => void appCommands.openControlWindow(e.id, e.name).catch(reportError))
    if (isTauri()) void useMirrorStore(nuxt.$pinia as Pinia).start()
  },
})
