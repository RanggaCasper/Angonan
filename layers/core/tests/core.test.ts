import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, h } from 'vue'
import { mount } from '@vue/test-utils'
import { SlotOutlet, contribute, contributionsOf, createRevisioned, emit, errorText, i18n, on, RealtimeSocket, registerMessages, setLocale, toAppError, useBus, useT } from '../index'

declare module '../index' {
  interface AppSlots {
    'test.slot': { component: ReturnType<typeof h> | object }
  }
}

describe('bus', () => {
  it('delivers, unsubscribes and survives a broken handler', () => {
    const seen: string[] = []
    const log = vi.spyOn(console, 'error').mockImplementation(() => {})
    const off = on('core:notice', () => {
      throw new Error('broken')
    })
    const scope = effectScope()
    scope.run(() => useBus('core:notice', (e) => seen.push(e.message)))
    emit('core:notice', { message: 'a' })
    scope.stop()
    off()
    emit('core:notice', { message: 'b' })
    expect(seen).toEqual(['a'])
    expect(log).toHaveBeenCalledOnce()
    log.mockRestore()
  })
})

describe('contributions', () => {
  it('orders, replaces by id and removes', () => {
    const list = contributionsOf('app.nav')
    const nav = (to: string) => ({ to, label: () => to })
    contribute('app.nav', 'b', nav('/b'), 2)
    contribute('app.nav', 'a', nav('/a'), 1)
    const remove = contribute('app.nav', 'b', nav('/b2'), 3)
    expect(list.value.map((c) => c.to)).toEqual(['/a', '/b2'])
    remove()
    expect(list.value.map((c) => c.to)).toEqual(['/a'])
  })

  it('renders nothing for an empty slot and passes attributes', async () => {
    const w = mount(SlotOutlet, { props: { name: 'test.slot' }, attrs: { who: 'x' } })
    expect(w.text()).toBe('')
    contribute('test.slot', 't', { component: { props: ['who'], render(this: { who: string }) { return h('i', `halo ${this.who}`) } } })
    await w.vm.$nextTick()
    expect(w.text()).toBe('halo x')
  })
})

describe('errors', () => {
  afterEach(() => setLocale('id'))
  it('keeps typed errors and wraps the rest', () => {
    expect(toAppError({ code: 'deviceOffline', id: 'A' })).toEqual({ code: 'deviceOffline', id: 'A' })
    expect(toAppError(new Error('x'))).toEqual({ code: 'internal', detail: 'x' })
  })
  it('translates by code in both languages', () => {
    expect(errorText({ code: 'unauthorized', id: 'A1' })).toContain('A1')
    const id = errorText({ code: 'adbUnavailable', detail: 'x' })
    setLocale('en')
    expect(errorText({ code: 'adbUnavailable', detail: 'x' })).not.toBe(id)
    expect(errorText({ code: 'futureCode' })).toBe(i18n.global.t('core.errors.internal'))
  })
})

describe('i18n', () => {
  it('namespaces messages and falls back to Indonesian', () => {
    registerMessages('demo', { id: { hi: 'Halo {n}', only: 'Hanya' }, en: { hi: 'Hi {n}' } })
    const t = useT('demo')
    expect(t('hi', { n: 1 })).toBe('Halo 1')
    setLocale('en')
    expect(t('hi', { n: 1 })).toBe('Hi 1')
    expect(t('only')).toBe('Hanya')
    setLocale('id')
  })
})

describe('createRevisioned', () => {
  const setup = (revs: number[]) => {
    const applied: number[] = []
    let loads = 0
    const r = createRevisioned<{ rev: number }, { rev: number }>({
      load: async () => ({ rev: revs[Math.min(loads++, revs.length - 1)]! }),
      reset: (s) => applied.push(-s.rev),
      apply: (c) => applied.push(c.rev),
      onError: () => applied.push(NaN),
    })
    return { r, applied, loads: () => loads }
  }
  it('applies in order, ignores old and reloads on gaps', async () => {
    const { r, applied, loads } = setup([3, 9])
    r.push({ rev: 1 })
    await r.reload()
    r.push({ rev: 3 })
    r.push({ rev: 4 })
    expect(applied).toEqual([-3, 4])
    r.push({ rev: 8 })
    await vi.waitFor(() => expect(loads()).toBe(2))
    await vi.waitFor(() => expect(applied).toEqual([-3, 4, -9]))
    r.push({ rev: 10 })
    expect(applied.at(-1)).toBe(10)
  })
  it('replays events that arrive while loading', async () => {
    const { r, applied } = setup([5])
    const loading = r.reload()
    r.push({ rev: 5 })
    r.push({ rev: 6 })
    await loading
    expect(applied).toEqual([-5, 6])
  })
})

describe('RealtimeSocket', () => {
  class FakeWs {
    static all: FakeWs[] = []
    onopen?: () => void
    onclose?: () => void
    onmessage?: (e: { data: unknown }) => void
    sent: string[] = []
    constructor(readonly url: string) {
      FakeWs.all.push(this)
    }
    send(s: string) {
      this.sent.push(s)
    }
    close() {
      this.onclose?.()
    }
  }
  beforeEach(() => {
    vi.useFakeTimers()
    FakeWs.all = []
    vi.stubGlobal('WebSocket', FakeWs)
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })
  it('says hello first, reconnects, and stays closed after close()', () => {
    const onOpen = vi.fn()
    const s = new RealtimeSocket<{ t: string }>('input', { onOpen }, { url: 'ws://x', token: 'T' })
    expect(s.send({ t: 'a' })).toBe(false)
    s.connect()
    FakeWs.all[0]!.onopen!()
    expect(s.send({ t: 'a' })).toBe(true)
    expect(FakeWs.all[0]!.sent).toEqual(['{"token":"T","role":"input"}', '{"t":"a"}'])
    FakeWs.all[0]!.onclose!()
    expect(s.send({ t: 'b' })).toBe(false)
    vi.advanceTimersByTime(1500)
    FakeWs.all[1]!.onopen!()
    expect(onOpen).toHaveBeenCalledTimes(2)
    s.close()
    vi.advanceTimersByTime(5000)
    expect(FakeWs.all).toHaveLength(2)
  })
})
