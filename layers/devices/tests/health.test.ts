import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { registerMessages, setLocale } from '#layers/core'
import DeviceHealth from '../components/DeviceHealth.vue'
import type { DeviceHealth as Health } from '../generated/devices'
import en from '../locales/en.json'
import id from '../locales/id.json'

const health = vi.hoisted(() => vi.fn())
vi.mock('../generated/devices', () => ({ commands: { health } }))

const reading = (over: Partial<Health> = {}): Health => ({
  batteryTempC: 31.2, cpuTempC: 47.04, gpuTempC: null, currentMa: 1500, voltageMv: 4000, charging: true, charger: 'usb', ...over,
})

describe('DeviceHealth', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    health.mockReset()
    registerMessages('devices', { id, en })
    setLocale('id')
  })
  afterEach(() => vi.useRealTimers())

  it('shows a reading and polls while online', async () => {
    health.mockResolvedValueOnce(reading()).mockResolvedValue(reading({ currentMa: -300, charger: null }))
    const w = mount(DeviceHealth, { props: { id: 'A', online: true }, attachTo: document.createElement('dl') })
    await flushPromises()
    expect(w.text()).toContain('31.2 °C')
    expect(w.text()).toContain('47.0 °C')
    expect(w.find('.warm').text()).toBe('47.0 °C')
    expect(w.text()).toContain('+1500 mA')
    expect(w.text()).toContain('6.00 W')
    expect(w.text()).toContain('USB')
    await vi.advanceTimersByTimeAsync(2000)
    expect(w.text()).toContain('−300 mA')
    expect(w.text()).toContain('keluar')
    w.unmount()
    await vi.advanceTimersByTimeAsync(10000)
    expect(health).toHaveBeenCalledTimes(2)
  })

  it('does not poll offline phones and keeps trying after an error', async () => {
    const w = mount(DeviceHealth, { props: { id: 'A', online: false } })
    await flushPromises()
    expect(health).not.toHaveBeenCalled()
    health.mockRejectedValueOnce(new Error('x')).mockResolvedValue(reading())
    await w.setProps({ online: true })
    await flushPromises()
    expect(w.text()).toContain('Gagal membaca sensor')
    await vi.advanceTimersByTimeAsync(2000)
    expect(w.text()).not.toContain('Gagal membaca sensor')
    expect(w.text()).toContain('31.2 °C')
  })
})
