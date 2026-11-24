import type { RealtimeEndpoint } from '#layers/core'
import type { ProfileKind } from '../generated/stream'

/** Window to worker. */
export type ToWorker =
  | { t: 'init'; endpoint: RealtimeEndpoint }
  | { t: 'add'; handle: number; id: string; profile: ProfileKind; canvas: OffscreenCanvas }
  | { t: 'remove'; handle: number }

/** Worker to window. */
export type FromWorker =
  | { t: 'size'; handle: number; width: number; height: number }
  /** First frame after a start or restart. */
  | { t: 'frame'; handle: number }
  | { t: 'socket'; open: boolean }
