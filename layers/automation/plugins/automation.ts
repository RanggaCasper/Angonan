import { contribute, isTauri, registerMessages, useT } from '#layers/core'
// Types of the control-window slots; no runtime dependency on the layer.
import type {} from '#layers/mirror'
import { defineNuxtPlugin } from '#app'
import type { Pinia } from 'pinia'
import AutomationBadge from '../components/AutomationBadge.vue'
import RecordBanner from '../components/RecordBanner.vue'
import RecordButton from '../components/RecordButton.vue'
import en from '../locales/en.json'
import id from '../locales/id.json'
import { useAutomationStore } from '../stores/automation'

export default defineNuxtPlugin({
  name: 'layer:automation',
  dependsOn: ['pinia'],
  setup(nuxt) {
    registerMessages('automation', { id, en })
    const t = useT('automation')
    const store = useAutomationStore(nuxt.$pinia as Pinia)
    contribute('app.nav', 'automation', { to: '/automation', label: () => (store.running.length ? t('navRunning', { n: store.running.length }) : t('nav')) }, 30)
    contribute('devices.tile.badge', 'automation', { component: AutomationBadge }, 20)
    contribute('mirror.toolbar', 'automation', { component: RecordButton })
    contribute('mirror.banner', 'automation', { component: RecordBanner })
    if (isTauri()) void store.start()
  },
})
