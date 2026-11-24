import { realtimeEndpoint, useSettings } from '#layers/core'
import DecoderWorker from '../workers/decoder.worker?worker'
import { DecoderPool } from '../src/pool'

let pool: DecoderPool | null = null

/** One pool per window; null until the backend endpoint is known. */
export function usePool(): DecoderPool | null {
  const endpoint = realtimeEndpoint()
  if (!pool && endpoint) {
    const size = useSettings().value?.performance.decoderWorkers ?? 3
    pool = new DecoderPool(() => new DecoderWorker(), endpoint, size)
  }
  return pool
}
