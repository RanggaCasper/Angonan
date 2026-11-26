import type { JobSpec } from '../generated/batch'

export const KINDS = ['installApk', 'uninstall', 'launch', 'forceStop', 'push', 'pull', 'shell'] as const
export type Kind = (typeof KINDS)[number]

/** What `installApk` accepts; the same list as in the backend. */
export const APP_FILES = ['apk', 'apks', 'xapk', 'apkm', 'zip']

export interface BatchForm {
  kind: Kind
  path: string
  grant: boolean
  package: string
  remoteDir: string
  remote: string
  localDir: string
  command: string
  concurrency: number
}

export const emptyForm = (): BatchForm => ({
  kind: 'installApk', path: '', grant: false, package: '', remoteDir: '/sdcard/Download', remote: '', localDir: '', command: '', concurrency: 8,
})

/** Job of a form, or null while something is missing. The backend validates the rest. */
export function toSpec(f: BatchForm): JobSpec | null {
  const text = (s: string): string => s.trim()
  switch (f.kind) {
    case 'installApk':
      return f.path ? { kind: 'installApk', path: f.path, grant: f.grant } : null
    case 'uninstall':
    case 'launch':
    case 'forceStop':
      return text(f.package) ? { kind: f.kind, package: text(f.package) } : null
    case 'push':
      return f.path && text(f.remoteDir) ? { kind: 'push', local: f.path, remoteDir: text(f.remoteDir) } : null
    case 'pull':
      return text(f.remote) && f.localDir ? { kind: 'pull', remote: text(f.remote), localDir: f.localDir } : null
    case 'shell':
      return text(f.command) ? { kind: 'shell', command: f.command } : null
  }
}

/** The part of a job that tells it apart in a list. */
export function detailOf(spec: JobSpec): string {
  const name = (p: string): string => p.split(/[\\/]/).at(-1) ?? p
  switch (spec.kind) {
    case 'installApk':
      return name(spec.path)
    case 'uninstall':
    case 'launch':
    case 'forceStop':
      return spec.package
    case 'push':
      return `${name(spec.local)} → ${spec.remoteDir}`
    case 'pull':
      return spec.remote
    case 'shell':
      return spec.command
    case 'wallpaper':
      return spec.screens
  }
}
