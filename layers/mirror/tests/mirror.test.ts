import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { StreamDecoder } from '../src/decoder'
import { codecOf, FrameKind, parseFrame, parseSession, type Frame } from '../src/frames'
import { contain, keycodeOf, metaOf, needsClipboard, pointIn, shortcutOf, wheelSteps } from '../src/input'
import type { FromWorker, ToWorker } from '../src/messages'
import { DecoderPool } from '../src/pool'

const CONFIG = new Uint8Array([0, 0, 0, 1, 0x67, 0x42, 0xe0, 0x1e, 9, 0, 0, 0, 1, 0x68, 0xce])

describe('frames', () => {
  it('reads the documented header', () => {
    const raw = new Uint8Array([1, 2, 1, 2, 0, 0, 0, 1, 0, 0, 3, 4, 9, 8])
    expect(parseFrame(raw.buffer)).toEqual({ kind: FrameKind.Key, handle: 258, pts: 2 ** 32 + 772, payload: new Uint8Array([9, 8]) })
  })
  it('rejects other versions, kinds and short data', () => {
    for (const bytes of [[2, 0], [1, 9], []]) {
      const b = new Uint8Array(bytes.length ? 12 : 4)
      b.set(bytes)
      expect(parseFrame(b.buffer)).toBeNull()
    }
  })
  it('reads size and codec', () => {
    expect(parseSession(new Uint8Array([0, 0, 4, 56, 0, 0, 9, 96]))).toEqual({ width: 1080, height: 2400 })
    expect(parseSession(new Uint8Array(3))).toBeNull()
    expect(codecOf(CONFIG)).toBe('avc1.42e01e')
    expect(codecOf(new Uint8Array([0, 0, 1, 0x65, 1, 2, 3, 4]))).toBeNull()
  })
})

describe('StreamDecoder', () => {
  class FakeDecoder {
    static all: FakeDecoder[] = []
    state = 'unconfigured'
    decodeQueueSize = 0
    config: Record<string, unknown> = {}
    chunks: { type: string; data: Uint8Array }[] = []
    constructor(readonly cb: { output: (f: unknown) => void; error: (e: unknown) => void }) {
      FakeDecoder.all.push(this)
    }
    configure(c: Record<string, unknown>) {
      this.config = c
      this.state = 'configured'
    }
    decode(c: { type: string; data: Uint8Array }) {
      this.chunks.push(c)
    }
    close() {
      this.state = 'closed'
    }
  }
  const frame = (kind: FrameKind, payload: number[] | Uint8Array): Frame => ({ kind, handle: 1, pts: 0, payload: new Uint8Array(payload) })
  let clock = 0
  const sink = { resize: vi.fn(), draw: vi.fn(), refresh: vi.fn() }
  beforeEach(() => {
    FakeDecoder.all = []
    clock = 0
    vi.clearAllMocks()
    vi.stubGlobal('VideoDecoder', FakeDecoder)
    vi.stubGlobal('EncodedVideoChunk', class { constructor(o: object) { Object.assign(this, o) } })
    vi.spyOn(console, 'warn').mockImplementation(() => {})
  })
  afterEach(() => void vi.unstubAllGlobals())
  const live = (software = true) => {
    const d = new StreamDecoder(sink, software, () => clock)
    d.push(frame(FrameKind.Session, [0, 0, 0, 90, 0, 0, 0, 200]))
    d.push(frame(FrameKind.Config, CONFIG))
    d.push(frame(FrameKind.Key, [7]))
    return d
  }

  it('waits for config and keyframe, and prefixes the parameter sets', () => {
    const d = new StreamDecoder(sink, true, () => clock)
    d.push(frame(FrameKind.Delta, [1]))
    d.push(frame(FrameKind.Key, [1]))
    expect(FakeDecoder.all).toHaveLength(0)
    d.push(frame(FrameKind.Config, CONFIG))
    d.push(frame(FrameKind.Delta, [2]))
    d.push(frame(FrameKind.Key, [3]))
    d.push(frame(FrameKind.Delta, [4]))
    const dec = FakeDecoder.all[0]!
    expect(dec.chunks.map((c) => c.type)).toEqual(['key', 'delta'])
    expect([...dec.chunks[0]!.data]).toEqual([...CONFIG, 3])
    expect(dec.config).toMatchObject({ codec: 'avc1.42e01e', optimizeForLatency: true, hardwareAcceleration: 'prefer-software' })
  })

  it('draws and closes frames; frames of an old session are only closed', () => {
    const d = live()
    const old = FakeDecoder.all[0]!
    const f1 = { close: vi.fn() }
    old.cb.output(f1)
    expect(sink.draw).toHaveBeenCalledOnce()
    d.push(frame(FrameKind.Session, [0, 0, 0, 200, 0, 0, 0, 90]))
    expect(old.state).toBe('closed')
    const f2 = { close: vi.fn() }
    old.cb.output(f2)
    expect(sink.draw).toHaveBeenCalledOnce()
    expect(f1.close).toHaveBeenCalled()
    expect(f2.close).toHaveBeenCalled()
    expect(sink.resize).toHaveBeenLastCalledWith(200, 90)
  })

  it('drops a backlog until the next keyframe and asks at most once a second', () => {
    const d = live()
    const dec = FakeDecoder.all[0]!
    dec.decodeQueueSize = 9
    d.push(frame(FrameKind.Delta, [1]))
    dec.decodeQueueSize = 0
    d.push(frame(FrameKind.Delta, [2]))
    expect(dec.chunks).toHaveLength(1)
    expect(sink.refresh).toHaveBeenCalledOnce()
    d.push(frame(FrameKind.Key, [3]))
    dec.decodeQueueSize = 9
    d.push(frame(FrameKind.Delta, [4]))
    expect(sink.refresh).toHaveBeenCalledOnce()
    clock = 1500
    d.push(frame(FrameKind.Key, [5]))
    d.push(frame(FrameKind.Delta, [6]))
    expect(sink.refresh).toHaveBeenCalledTimes(2)
  })

  it('falls back to software after a decoder error', () => {
    const d = live(false)
    expect(FakeDecoder.all[0]!.config.hardwareAcceleration).toBe('no-preference')
    FakeDecoder.all[0]!.cb.error(new Error('gpu'))
    expect(sink.refresh).toHaveBeenCalledOnce()
    d.push(frame(FrameKind.Key, [1]))
    expect(FakeDecoder.all[1]!.config.hardwareAcceleration).toBe('prefer-software')
  })
})

describe('DecoderPool', () => {
  const make = (size: number) => {
    const workers: { sent: ToWorker[]; onmessage: ((e: MessageEvent<FromWorker>) => void) | null }[] = []
    const pool = new DecoderPool(
      () => {
        const w = { sent: [] as ToWorker[], onmessage: null, postMessage(m: ToWorker) { this.sent.push(m) } }
        workers.push(w)
        return w
      },
      { url: 'ws://x', token: 't' },
      size,
    )
    return { pool, workers }
  }
  const canvas = {} as OffscreenCanvas

  it('starts workers on demand, balances and reuses', () => {
    const { pool, workers } = make(2)
    const offs = ['A', 'B', 'C', 'D'].map((id) => pool.attach(id, 'thumb', canvas))
    expect(workers).toHaveLength(2)
    expect(workers.map((w) => w.sent.filter((m) => m.t === 'add').length)).toEqual([2, 2])
    expect(workers[0]!.sent[0]).toEqual({ t: 'init', endpoint: { url: 'ws://x', token: 't' } })
    offs.forEach((off) => off())
    offs[0]!()
    expect(workers.flatMap((w) => w.sent).filter((m) => m.t === 'remove')).toHaveLength(4)
    pool.attach('E', 'full', canvas)
    expect(workers).toHaveLength(2)
  })

  it('routes events by handle and forgets detached streams', () => {
    const { pool, workers } = make(1)
    const onSize = vi.fn()
    const onFrame = vi.fn()
    const off = pool.attach('A', 'thumb', canvas, { onSize, onFrame })
    const add = workers[0]!.sent.find((m) => m.t === 'add')!
    const say = (m: FromWorker) => workers[0]!.onmessage!({ data: m } as MessageEvent<FromWorker>)
    say({ t: 'size', handle: add.handle, width: 1, height: 2 })
    say({ t: 'frame', handle: add.handle })
    say({ t: 'frame', handle: 999 })
    off()
    say({ t: 'frame', handle: add.handle })
    expect(onSize).toHaveBeenCalledExactlyOnceWith(1, 2)
    expect(onFrame).toHaveBeenCalledOnce()
  })
})

describe('input', () => {
  const ev = { code: '', ctrlKey: false, metaKey: false, altKey: false, shiftKey: false }
  it('maps keys and shortcuts', () => {
    expect(keycodeOf('Enter')).toBe(66)
    expect(keycodeOf('KeyA')).toBeNull()
    expect(shortcutOf({ ...ev, code: 'KeyA', ctrlKey: true })).toBe(29)
    expect(shortcutOf({ ...ev, code: 'KeyZ', ctrlKey: true })).toBe(54)
    expect(shortcutOf({ ...ev, code: 'KeyV', ctrlKey: true })).toBeNull()
    expect(shortcutOf({ ...ev, code: 'KeyA', ctrlKey: true, altKey: true })).toBeNull()
    expect(metaOf({ ...ev, shiftKey: true, ctrlKey: true })).toBe(0x1001)
  })
  it('sends non-ASCII through the clipboard', () => {
    expect(needsClipboard('halo 123!')).toBe(false)
    expect(needsClipboard('é')).toBe(true)
    expect(needsClipboard('🙂')).toBe(true)
  })
  it('normalises positions and keeps them inside', () => {
    const rect = { left: 10, top: 20, width: 100, height: 200 }
    expect(pointIn(rect, 60, 120)).toEqual({ x: 0.5, y: 0.5 })
    expect(pointIn(rect, -50, 900)).toEqual({ x: 0, y: 1 })
    expect(pointIn({ ...rect, width: 0 }, 60, 120).x).toBe(0)
  })
  it('fits the video', () => {
    expect(contain({ width: 400, height: 400 }, { width: 100, height: 200 })).toEqual({ width: 200, height: 400 })
    expect(contain({ width: 400, height: 100 }, { width: 0, height: 0 })).toEqual({ width: 400, height: 100 })
  })
  it('converts wheel units', () => {
    expect(wheelSteps({ deltaX: 0, deltaY: 100, deltaMode: 0 })).toEqual({ dx: 0, dy: -1 })
    expect(wheelSteps({ deltaX: 3, deltaY: -9000, deltaMode: 1 })).toEqual({ dx: 1, dy: 4 })
  })
})
