import { contribute, isTauri, registerMessages, useT } from '#layers/core'
// Types of the optional control-window slots; no runtime dependency on the layer.
import type {} from '#layers/mirror'
import { defineNuxtPlugin } from '#app'
import type { Pinia } from 'pinia'
import ControlActions from '../components/ControlActions.vue'
import en from '../locales/en.json'
import id from '../locales/id.json'
import { useBatchStore } from '../stores/batch'

export default defineNuxtPlugin({
  name: 'layer:batch',
  dependsOn: ['pinia'],
  setup(nuxt) {
    registerMessages('batch', { id, en })
    const t = useT('batch')
    const store = useBatchStore(nuxt.$pinia as Pinia)
    contribute('app.nav', 'batch', { to: '/batch', label: () => (store.running ? t('navRunning', { n: store.running }) : t('nav')) }, 20)
    contribute('app.nav', 'wallpaper', { to: '/wallpaper', label: () => t('wallpaper.nav') }, 21)
    contribute('mirror.toolbar', 'batch', { component: ControlActions }, 50)
    if (isTauri()) void store.start()
  },
})
