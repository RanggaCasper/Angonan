import { RealtimeSocket } from '#layers/core/worker'
import type { ProfileKind, VideoClientMsg } from '../generated/stream'
import { StreamDecoder } from '../src/decoder'
import { parseFrame } from '../src/frames'
import type { FromWorker, ToWorker } from '../src/messages'

interface Stream {
  id: string
  profile: ProfileKind
  decoder: StreamDecoder
}

const streams = new Map<number, Stream>()
let socket: RealtimeSocket<VideoClientMsg> | null = null

const post = (message: FromWorker): void => {
  self.postMessage(message)
}

function subscribe(handle: number, s: Stream): void {
  socket?.send({ t: 'sub', id: s.id, handle, profile: s.profile })
}

function add(handle: number, id: string, profile: ProfileKind, canvas: OffscreenCanvas): void {
  const ctx = canvas.getContext('2d', { alpha: false })
  let shown = false
  const decoder = new StreamDecoder(
    {
      resize(width, height) {
        shown = false
        post({ t: 'size', handle, width, height })
      },
      draw(frame) {
        // Resizing clears the canvas, so it waits for the first new frame.
        if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
          canvas.width = frame.displayWidth
          canvas.height = frame.displayHeight
        }
        ctx?.drawImage(frame, 0, 0)
        if (!shown) {
          shown = true
          post({ t: 'frame', handle })
        }
      },
      refresh() {
        socket?.send({ t: 'refresh', handle })
      },
    },
    // Many small streams decode more evenly in software (docs/reports/spike-r1.md).
    profile === 'thumb',
  )
  const stream = { id, profile, decoder }
  streams.set(handle, stream)
  subscribe(handle, stream)
}

self.onmessage = (event: MessageEvent<ToWorker>) => {
  const m = event.data
  if (m.t === 'init') {
    socket = new RealtimeSocket<VideoClientMsg>(
      'video',
      {
        onOpen() {
          post({ t: 'socket', open: true })
          for (const [handle, s] of streams) subscribe(handle, s)
        },
        onClose() {
          post({ t: 'socket', open: false })
        },
        onBinary(data) {
          const frame = parseFrame(data)
          if (frame) streams.get(frame.handle)?.decoder.push(frame)
        },
      },
      m.endpoint,
    )
    socket.connect()
  } else if (m.t === 'add') {
    add(m.handle, m.id, m.profile, m.canvas)
  } else {
    streams.get(m.handle)?.decoder.close()
    streams.delete(m.handle)
    socket?.send({ t: 'unsub', handle: m.handle })
  }
}
