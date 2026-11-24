import type { RealtimeEndpoint, RealtimeHello } from '../generated/shell-app'

export type SocketStatus = 'connecting' | 'open' | 'closed'

let shared: RealtimeEndpoint | null = null

/** Sets the endpoint for sockets created without one (main thread only). */
export function setRealtimeEndpoint(endpoint: RealtimeEndpoint): void {
  shared = endpoint
}

export function realtimeEndpoint(): RealtimeEndpoint | null {
  return shared
}

const RETRY_MS = 1000

/**
 * One role on the local realtime socket. Works in windows and in workers.
 * Reconnects by itself; `onOpen` runs on every (re)connection.
 */
export class RealtimeSocket<Message extends object> {
  status: SocketStatus = 'closed'
  private ws: WebSocket | null = null
  private retry: ReturnType<typeof setTimeout> | null = null
  private stopped = true

  constructor(
    private readonly role: 'video' | 'input',
    private readonly handlers: { onOpen?: () => void; onBinary?: (data: ArrayBuffer) => void; onClose?: () => void } = {},
    private readonly endpoint: RealtimeEndpoint | null = shared,
  ) {}

  connect(): void {
    this.stopped = false
    const endpoint = this.endpoint ?? shared
    if (this.ws || !endpoint) return
    this.status = 'connecting'
    const ws = new WebSocket(endpoint.url)
    ws.binaryType = 'arraybuffer'
    this.ws = ws
    ws.onopen = () => {
      const hello: RealtimeHello = { token: endpoint.token, role: this.role }
      ws.send(JSON.stringify(hello))
      this.status = 'open'
      this.handlers.onOpen?.()
    }
    ws.onmessage = (e: MessageEvent) => {
      if (e.data instanceof ArrayBuffer) this.handlers.onBinary?.(e.data)
    }
    ws.onclose = () => {
      if (this.ws !== ws) return
      this.ws = null
      this.status = 'closed'
      this.handlers.onClose?.()
      if (!this.stopped) this.retry = setTimeout(() => this.connect(), RETRY_MS)
    }
  }

  /** False when the socket is not open; nothing is queued. */
  send(message: Message): boolean {
    if (this.status !== 'open' || !this.ws) return false
    this.ws.send(JSON.stringify(message))
    return true
  }

  close(): void {
    this.stopped = true
    if (this.retry) clearTimeout(this.retry)
    const ws = this.ws
    this.ws = null
    this.status = 'closed'
    ws?.close()
  }
}
