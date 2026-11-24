import { shallowRef } from 'vue'
import { commands } from '../generated/shell-app'

const enabled = shallowRef<ReadonlySet<string>>(new Set())

/** Asks the backend which modules it was built with. */
export async function loadModules(): Promise<void> {
  const modules = await commands.getModules()
  enabled.value = new Set(modules.filter((m) => m.enabled).map((m) => m.name))
}

export function isModuleEnabled(name: string): boolean {
  return enabled.value.has(name)
}
