import { contribute, isTauri, registerMessages, useT } from '#layers/core'
import { defineNuxtPlugin } from '#app'
import type { Pinia } from 'pinia'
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
    if (isTauri()) void store.start()
  },
})
