import { contribute, isTauri, registerMessages, useT } from '#layers/core'
import { defineNuxtPlugin } from '#app'
import type { Pinia } from 'pinia'
import AdbIndicator from '../components/AdbIndicator.vue'
import DevicesPanel from '../components/DevicesPanel.vue'
import en from '../locales/en.json'
import id from '../locales/id.json'
import { useDevicesStore } from '../stores/devices'

export default defineNuxtPlugin({
  name: 'layer:devices',
  dependsOn: ['pinia'],
  setup(nuxt) {
    registerMessages('devices', { id, en })
    const t = useT('devices')
    contribute('app.nav', 'devices', { to: '/', label: () => t('nav') }, 10)
    contribute('app.status', 'devices', { component: AdbIndicator })
    contribute('app.sidebar', 'devices', { component: DevicesPanel, path: '/' }, 10)
    if (isTauri()) void useDevicesStore(nuxt.$pinia as Pinia).start()
  },
})
