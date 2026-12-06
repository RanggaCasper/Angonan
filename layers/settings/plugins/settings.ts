import { contribute, isTauri, registerMessages, useT } from '#layers/core'
import { defineNuxtPlugin } from '#app'
import UpdateNotice from '../components/UpdateNotice.vue'
import en from '../locales/en.json'
import id from '../locales/id.json'
import { CHECK_EVERY_MS, checkForUpdate } from '../src/update'

export default defineNuxtPlugin({
  name: 'layer:settings',
  setup() {
    registerMessages('settings', { id, en })
    const t = useT('settings')
    contribute('app.nav', 'settings', { to: '/settings', label: () => t('nav') }, 90)
    contribute('app.status', 'update', { component: UpdateNotice }, 110)
    // Control windows load the same layers; only the main window looks for updates.
    if (isTauri() && !location.pathname.startsWith('/control')) {
      const check = () => void checkForUpdate(true, (r) => t('update.available', { version: r.version }))
      setTimeout(check, 5000)
      setInterval(check, CHECK_EVERY_MS)
    }
  },
})
