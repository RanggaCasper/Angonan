import { mount } from '@vue/test-utils'
import { readFileSync } from 'node:fs'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { BRAND_MARK, BrandLogo, DeviceTile, dismissToast, showToast, UiBadge, UiButton, UiDialog, UiField, UiStatus, UiToasts, useToasts } from '../index'

describe('tokens', () => {
  it('contain the brand colours', () => {
    const css = readFileSync('layers/ui/assets/tokens.css', 'utf8').toLowerCase()
    for (const c of ['#0b1512', '#13211c', '#16382f', '#e8f0ec', '#9db0a8', '#2fb896', '#b6f03c', '#ff8a52', '#ff6b5e']) {
      expect(css).toContain(c)
    }
  })
})

describe('DeviceTile', () => {
  const props = { name: 'Kasir', serial: 'R58', tone: 'lime' as const, status: 'Online', selected: false, detailLabel: 'Detail' }
  it('picks like a file manager and opens on double click', async () => {
    const w = mount(DeviceTile, { props: { ...props, openable: true } })
    await w.trigger('click')
    await w.get('.screen').trigger('click', { ctrlKey: true })
    await w.get('.name').trigger('click', { shiftKey: true })
    await w.trigger('click', { shiftKey: true, ctrlKey: true })
    expect(w.emitted('pick')).toEqual([['only'], ['toggle'], ['range'], ['addRange']])
    expect(w.emitted('open')).toBeUndefined()
    await w.trigger('dblclick')
    await w.get('.screen').trigger('keydown', { key: 'Enter' })
    expect(w.emitted('open')).toHaveLength(2)
    await w.get('.more').trigger('click')
    expect(w.emitted('pick')).toHaveLength(4)
  })
  it('the second click of a double click only opens', async () => {
    const w = mount(DeviceTile, { props: { ...props, openable: true } })
    await w.trigger('click', { detail: 1 })
    await w.trigger('click', { detail: 2 })
    await w.trigger('dblclick')
    expect(w.emitted('pick')).toEqual([['only']])
    expect(w.emitted('open')).toHaveLength(1)
  })
  it('turns only the picture, with a button that does not select', async () => {
    const w = mount(DeviceTile, { props })
    expect(w.findAll('.more')).toHaveLength(1)
    expect(w.get('.media').classes()).not.toContain('quarter')
    await w.setProps({ rotateLabel: 'Putar', rotation: 90 })
    expect(w.get('.media').classes()).toContain('quarter')
    expect(w.get('.media').attributes('style')).toContain('--turn: 90deg')
    await w.get('[aria-label=Putar]').trigger('click')
    expect(w.emitted('rotate')).toHaveLength(1)
    expect(w.emitted('pick')).toBeUndefined()
    await w.setProps({ rotation: 180 })
    expect(w.get('.media').classes()).not.toContain('quarter')
  })
  it('does not open a device that cannot be shown', async () => {
    const w = mount(DeviceTile, { props })
    await w.trigger('dblclick')
    expect(w.emitted('open')).toBeUndefined()
  })
  it('shows status as text and marks selection', async () => {
    const w = mount(DeviceTile, { props })
    expect(w.text()).toContain('Online')
    expect(w.classes()).not.toContain('selected')
    await w.setProps({ selected: true })
    expect(w.classes()).toContain('selected')
    expect(w.get('.screen').attributes('aria-pressed')).toBe('true')
    await w.get('.screen').trigger('keydown', { key: ' ' })
    expect(w.emitted('pick')).toEqual([['toggle']])
    expect(w.emitted('open')).toBeUndefined()
  })
})

describe('brand', () => {
  it('the logo has a name for screen readers', () => {
    expect(mount(BrandLogo).get('[role=img]').attributes('aria-label')).toBe('Angonan')
  })
  it('the mark for canvases is the mark of the SVG', () => {
    const svg = readFileSync('layers/ui/assets/brand/mark.svg', 'utf8')
    const { viewBox, body, dot } = BRAND_MARK
    expect(svg).toContain(`viewBox="${viewBox.join(' ')}"`)
    expect(svg).toContain(`d="${body}"`)
    expect(svg).toContain(`cx="${dot.cx}" cy="${dot.cy}" r="${dot.r}"`)
  })
})

describe('basics', () => {
  it('render content', () => {
    expect(mount(UiButton, { slots: { default: 'Ok' } }).text()).toBe('Ok')
    expect(mount(UiBadge, { props: { tone: 'lime' }, slots: { default: 'M' } }).text()).toBe('M')
    expect(mount(UiStatus, { props: { tone: 'danger', label: 'Offline' } }).text()).toBe('Offline')
  })
  it('a field connects label and control', () => {
    const w = mount(UiField, { props: { label: 'Nama' }, slots: { default: '<template #default="{ id }"><input :id="id" /></template>' } })
    expect(w.get('input').attributes('id')).toBe(w.get('label').attributes('for'))
  })
  it('a dialog closes by button', async () => {
    const w = mount(UiDialog, { props: { title: 'T', closeLabel: 'Tutup' } })
    await w.get('.x').trigger('click')
    expect(w.emitted('close')).toHaveLength(1)
  })
})

describe('toasts', () => {
  beforeEach(() => void vi.useFakeTimers())
  afterEach(() => void vi.useRealTimers())
  it('do not repeat, are limited and expire', async () => {
    const list = useToasts()
    showToast('info', 'a')
    showToast('info', 'a')
    expect(list.value).toHaveLength(1)
    for (const m of 'bcdefg') showToast('error', m)
    expect(list.value).toHaveLength(4)
    const w = mount(UiToasts, { props: { closeLabel: 'Tutup' } })
    expect(w.findAll('[role=alert]')).toHaveLength(4)
    dismissToast(list.value[0]!.id)
    expect(list.value).toHaveLength(3)
    vi.runAllTimers()
    expect(list.value).toHaveLength(0)
  })
})
