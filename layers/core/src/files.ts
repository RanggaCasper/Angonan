import { open } from '@tauri-apps/plugin-dialog'
import { reportError } from './errors'

/** Lets the operator choose a file; null when cancelled. */
export async function pickFile(title: string, extensions?: string[]): Promise<string | null> {
  try {
    const filters = extensions ? [{ name: extensions.join(', '), extensions }] : []
    return await open({ title, multiple: false, directory: false, filters })
  } catch (e) {
    reportError(e)
    return null
  }
}

export async function pickFolder(title: string): Promise<string | null> {
  try {
    return await open({ title, multiple: false, directory: true })
  } catch (e) {
    reportError(e)
    return null
  }
}
