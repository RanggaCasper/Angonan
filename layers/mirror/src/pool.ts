import type { RealtimeEndpoint } from '#layers/core'
import type { ProfileKind } from '../generated/stream'
import type { FromWorker, ToWorker } from './messages'

export interface StreamEvents {
  onSize?: (width: number, height: number) => void
  onFrame?: () => void
}

interface PoolWorker {
  postMessage(message: ToWorker, transfer?: Transferable[]): void
  onmessage: ((event: MessageEvent<FromWorker>) => void) | null
}

interface Slot {
  worker: PoolWorker
  load: number
}

/** Spreads streams over decoder workers. */
export class DecoderPool {
  private readonly slots: Slot[] = []
  private readonly streams = new Map<number, { slot: Slot; weight: number; events: StreamEvents }>()
  private next = 0

  constructor(
    private readonly create: () => PoolWorker,
    private readonly endpoint: RealtimeEndpoint,
    private readonly size: number,
  ) {}

  /** Shows a device on a canvas until the returned function is called. */
  attach(id: string, profile: ProfileKind, canvas: OffscreenCanvas, events: StreamEvents = {}): () => void {
    const handle = this.freeHandle()
    const slot = this.pick()
    const weight = profile === 'full' ? 8 : 1
    slot.load += weight
    this.streams.set(handle, { slot, weight, events })
    slot.worker.postMessage({ t: 'add', handle, id, profile, canvas }, [canvas])
    return () => {
      if (!this.streams.delete(handle)) return
      slot.load -= weight
      slot.worker.postMessage({ t: 'remove', handle })
    }
  }

  private freeHandle(): number {
    do this.next = (this.next + 1) & 0xffff
    while (this.streams.has(this.next))
    return this.next
  }

  private pick(): Slot {
    const idle = this.slots.find((s) => s.load === 0)
    if (idle) return idle
    if (this.slots.length < this.size) {
      const worker = this.create()
      worker.onmessage = (e) => this.receive(e.data)
      worker.postMessage({ t: 'init', endpoint: this.endpoint })
      const slot = { worker, load: 0 }
      this.slots.push(slot)
      return slot
    }
    return this.slots.reduce((a, b) => (b.load < a.load ? b : a))
  }

  private receive(m: FromWorker): void {
    if (m.t === 'socket') return
    const events = this.streams.get(m.handle)?.events
    if (m.t === 'size') events?.onSize?.(m.width, m.height)
    else events?.onFrame?.()
  }
}
