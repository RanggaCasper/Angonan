import { contribute, registerMessages, useT } from '#layers/core'
import { defineNuxtPlugin } from '#app'
import en from '../locales/en.json'
import id from '../locales/id.json'

export default defineNuxtPlugin({
  name: 'layer:settings',
  setup() {
    registerMessages('settings', { id, en })
    const t = useT('settings')
    contribute('app.nav', 'settings', { to: '/settings', label: () => t('nav') }, 90)
  },
})
