export const enum FrameKind {
  Session = 0,
  Config = 1,
  Key = 2,
  Delta = 3,
}

export interface Frame {
  kind: FrameKind
  handle: number
  /** Microseconds. */
  pts: number
  payload: Uint8Array<ArrayBuffer>
}

const VERSION = 1
const HEADER = 12

/** Binary message of the video socket; null for anything unknown. */
export function parseFrame(data: ArrayBuffer): Frame | null {
  if (data.byteLength < HEADER) return null
  const view = new DataView(data)
  const kind = view.getUint8(1)
  if (view.getUint8(0) !== VERSION || kind > FrameKind.Delta) return null
  return {
    kind,
    handle: view.getUint16(2),
    pts: view.getUint32(4) * 2 ** 32 + view.getUint32(8),
    payload: new Uint8Array(data, HEADER),
  }
}

export function parseSession(payload: Uint8Array): { width: number; height: number } | null {
  if (payload.byteLength < 8) return null
  const view = new DataView(payload.buffer, payload.byteOffset)
  return { width: view.getUint32(0), height: view.getUint32(4) }
}

/** WebCodecs codec string from the SPS of an Annex B config packet. */
export function codecOf(config: Uint8Array): string | null {
  for (let i = 0; i + 6 < config.length; i++) {
    if (config[i] === 0 && config[i + 1] === 0 && config[i + 2] === 1 && (config[i + 3]! & 0x1f) === 7) {
      return `avc1.${[4, 5, 6].map((o) => config[i + o]!.toString(16).padStart(2, '0')).join('')}`
    }
  }
  return null
}
