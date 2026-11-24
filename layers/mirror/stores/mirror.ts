import { onTauri, reportError } from '#layers/core'
import { defineStore } from 'pinia'
import { effectScope, shallowReactive } from 'vue'
import { events as controlEvents, type ControlState } from '../generated/control'
import { events, type StreamState } from '../generated/stream'

export const useMirrorStore = defineStore('mirror', () => {
  const streams = shallowReactive(new Map<string, StreamState>())
  const controls = shallowReactive(new Map<string, ControlState>())
  let started = false

  async function start(): Promise<void> {
    if (started) return
    started = true
    try {
      await effectScope(true).run(async () => {
        await Promise.all([
          onTauri(events.streamStateChanged, (s) => streams.set(s.id, s)),
          onTauri(controlEvents.controlStateChanged, (s) => controls.set(s.id, s)),
        ])
      })
    } catch (e) {
      started = false
      reportError(e)
    }
  }

  return { controls, start, streams }
})
