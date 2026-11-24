import { appCommands, initSettings, isModuleEnabled, isTauri, loadModules, registerMessages, reportError, setRealtimeEndpoint, useT } from '#layers/core'
import { useRuntimeConfig } from '#app'
import { ref } from 'vue'
import en from '../locales/en.json'
import id from '../locales/id.json'

registerMessages('app', { id, en })

/** Gets everything pages need before the first one is shown. */
export function useBoot() {
  const t = useT('app')
  const ready = ref(false)
  /** Layers that this frontend has but the backend was built without. */
  const outdated = ref<string[]>([])
  const layers = useRuntimeConfig().public.optionalLayers as string[]

  async function boot(): Promise<void> {
    if (!isTauri()) return
    const [endpoint] = await Promise.all([appCommands.getRealtimeEndpoint(), initSettings(), loadModules()])
    setRealtimeEndpoint(endpoint)
    outdated.value = layers.filter((l) => !isModuleEnabled(l))
  }

  boot()
    .catch(reportError)
    .finally(() => {
      ready.value = true
    })
  return { t, ready, outdated }
}
