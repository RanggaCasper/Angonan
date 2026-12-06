import { getVersion } from '@tauri-apps/api/app'
import { openUrl } from '@tauri-apps/plugin-opener'
import { reportError } from './errors'
import { isTauri } from './tauri'

/** Version of the running app, as in tauri.conf.json; null in a plain browser. */
export async function appVersion(): Promise<string | null> {
  return isTauri() ? getVersion() : null
}

/** Opens a page in the default browser. The backend only allows the project's release pages. */
export async function openExternal(url: string): Promise<void> {
  try {
    if (isTauri()) await openUrl(url)
    else window.open(url, '_blank', 'noopener')
  } catch (e) {
    reportError(e)
  }
}
