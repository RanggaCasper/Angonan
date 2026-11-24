import { codecOf, FrameKind, parseSession, type Frame } from './frames'

/** Frames waiting in the decoder before newer ones are dropped. */
const MAX_QUEUE = 8
const REFRESH_INTERVAL = 1000

export interface DecoderSink {
  resize(width: number, height: number): void
  draw(frame: VideoFrame): void
  /** Asks the backend for a keyframe. */
  refresh(): void
}

/** Turns the packets of one stream into drawn frames. */
export class StreamDecoder {
  private decoder: VideoDecoder | null = null
  private config: Uint8Array | null = null
  private needKey = true
  private lastRefresh = -Infinity
  private software: boolean

  constructor(
    private readonly sink: DecoderSink,
    preferSoftware: boolean,
    private readonly now: () => number = () => performance.now(),
  ) {
    this.software = preferSoftware
  }

  push(frame: Frame): void {
    switch (frame.kind) {
      case FrameKind.Session: {
        const size = parseSession(frame.payload)
        if (size) this.sink.resize(size.width, size.height)
        this.reset()
        return
      }
      case FrameKind.Config:
        this.config = frame.payload.slice()
        this.reset()
        return
      case FrameKind.Key:
        this.key(frame)
        return
      case FrameKind.Delta:
        this.delta(frame)
    }
  }

  close(): void {
    this.reset()
  }

  private reset(): void {
    if (this.decoder && this.decoder.state !== 'closed') this.decoder.close()
    this.decoder = null
    this.needKey = true
  }

  private open(): VideoDecoder | null {
    const codec = this.config && codecOf(this.config)
    if (!codec) return null
    const decoder = new VideoDecoder({
      output: (frame) => {
        if (this.decoder === decoder) this.sink.draw(frame)
        frame.close()
      },
      error: (e) => {
        console.warn('decoder', e)
        if (this.decoder !== decoder) return
        this.decoder = null
        // Hardware decoders can run out; software always works.
        this.software = true
        this.lost()
      },
    })
    decoder.configure({
      codec,
      optimizeForLatency: true,
      hardwareAcceleration: this.software ? 'prefer-software' : 'no-preference',
    })
    return decoder
  }

  private key(frame: Frame): void {
    if (!this.config) return
    this.decoder ??= this.open()
    if (!this.decoder) return
    // Annex B without description: parameter sets travel with the keyframe.
    const data = new Uint8Array(this.config.length + frame.payload.length)
    data.set(this.config)
    data.set(frame.payload, this.config.length)
    this.needKey = false
    this.decode('key', frame.pts, data)
  }

  private delta(frame: Frame): void {
    if (this.needKey || !this.decoder) return
    if (this.decoder.decodeQueueSize > MAX_QUEUE) {
      this.lost()
      return
    }
    this.decode('delta', frame.pts, frame.payload)
  }

  private decode(type: 'key' | 'delta', timestamp: number, data: Uint8Array): void {
    try {
      this.decoder?.decode(new EncodedVideoChunk({ type, timestamp, data: data as Uint8Array<ArrayBuffer> }))
    } catch (e) {
      console.warn('decode', e)
      this.reset()
      this.lost()
    }
  }

  private lost(): void {
    this.needKey = true
    const now = this.now()
    if (now - this.lastRefresh >= REFRESH_INTERVAL) {
      this.lastRefresh = now
      this.sink.refresh()
    }
  }
}
