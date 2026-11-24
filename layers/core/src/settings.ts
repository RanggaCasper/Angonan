import { readonly, ref, type DeepReadonly, type Ref } from 'vue'
import { commands, events, type Settings } from '../generated/settings'
import { setLocale } from './i18n'

const settings = ref<Settings | null>(null)

function accept(next: Settings): void {
  settings.value = next
  setLocale(next.language)
}

export async function initSettings(): Promise<void> {
  await events.settingsChanged.listen((e) => {
    accept(e.payload)
  })
  accept(await commands.get())
}

/** Current settings; null until loaded. */
export function useSettings(): DeepReadonly<Ref<Settings | null>> {
  return readonly(settings)
}

export async function saveSettings(next: Settings): Promise<void> {
  accept(await commands.set(next))
}
