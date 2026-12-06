import { appVersion, emit, openExternal } from '#layers/core'
import { ref } from 'vue'

export const REPO = 'RanggaCasper/Angonan'
const LATEST = `https://api.github.com/repos/${REPO}/releases/latest`
export const RELEASES_PAGE = `https://github.com/${REPO}/releases`
/** How often a running app looks again. */
export const CHECK_EVERY_MS = 24 * 60 * 60 * 1000

export interface Release {
  version: string
  url: string
  name: string
}

/** Numeric parts of "v1.2.3" or "1.2.3-beta.1"; null when it is not a version. */
function parts(version: string): { core: number[]; pre: boolean } | null {
  const m = /^v?(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.-]+)?$/.exec(version.trim())
  if (!m) return null
  return { core: [Number(m[1]), Number(m[2]), Number(m[3])], pre: m[4] !== undefined }
}

/** Whether `latest` is a newer version than `current`. A pre-release of the same version is older. */
export function isNewer(latest: string, current: string): boolean {
  const a = parts(latest)
  const b = parts(current)
  if (!a || !b) return false
  for (let i = 0; i < 3; i++) {
    if (a.core[i] !== b.core[i]) return a.core[i]! > b.core[i]!
  }
  return b.pre && !a.pre
}

/**
 * Asks GitHub for the latest published release (drafts and pre-releases are skipped by
 * GitHub itself). Returns it only when it is newer than `current`.
 */
export async function findUpdate(current: string, fetcher: typeof fetch = fetch): Promise<Release | null> {
  const res = await fetcher(LATEST, { headers: { Accept: 'application/vnd.github+json' } })
  // No release has been published yet.
  if (res.status === 404) return null
  if (!res.ok) throw new Error(`GitHub ${res.status}`)
  const body = (await res.json()) as { tag_name?: string; html_url?: string; name?: string | null }
  const tag = body.tag_name ?? ''
  if (!isNewer(tag, current)) return null
  // Only links into the project's release pages; the backend refuses anything else anyway.
  const url = body.html_url?.startsWith(`${RELEASES_PAGE}/`) ? body.html_url : `${RELEASES_PAGE}/latest`
  return { version: tag.replace(/^v/, ''), url, name: body.name || tag }
}

export type CheckState = 'idle' | 'checking' | 'upToDate' | 'available' | 'failed'

export const currentVersion = ref<string | null>(null)
export const latest = ref<Release | null>(null)
export const checkState = ref<CheckState>('idle')

/**
 * Checks once and updates the shared state. `quiet` is for the automatic check: a failure
 * (offline, rate limit) then stays silent, and only a new version is announced.
 */
export async function checkForUpdate(quiet: boolean, announce?: (r: Release) => string): Promise<void> {
  if (checkState.value === 'checking') return
  currentVersion.value ??= await appVersion()
  if (!currentVersion.value) return
  checkState.value = 'checking'
  try {
    const found = await findUpdate(currentVersion.value)
    const isNew = found && found.version !== latest.value?.version
    latest.value = found
    checkState.value = found ? 'available' : 'upToDate'
    if (found && isNew && announce) emit('core:notice', { kind: 'info', message: announce(found) })
  } catch {
    checkState.value = quiet ? 'idle' : 'failed'
  }
}

export function openRelease(): void {
  void openExternal(latest.value?.url ?? RELEASES_PAGE)
}
