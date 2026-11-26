import { BRAND_MARK, BRAND_WORDMARK } from '#layers/ui'

/**
 * Wallpapers that name a phone, drawn on a canvas at the size of its screen.
 *
 * The layout is an asset tag: the mark and lettering at the top, one large name or number,
 * a rule, and the facts a technician reads off the phone (model, serial). Everything is placed
 * in units of the width (`u`, 1/1080) or the height, so a preview and the real picture match.
 */

export const THEMES = ['night', 'chalk', 'signal'] as const
export type Theme = (typeof THEMES)[number]

export interface Palette {
  background: string
  /** Large brand shape behind the text, close to the background. */
  shape: string
  text: string
  muted: string
  line: string
  accent: string
  markBody: string
  markDot: string
}

export const PALETTES: Record<Theme, Palette> = {
  night: { background: '#0b1512', shape: '#0f1c17', text: '#e8f0ec', muted: '#8fa39a', line: '#24392f', accent: '#b6f03c', markBody: '#2fb896', markDot: '#b6f03c' },
  chalk: { background: '#edf1ea', shape: '#e4e9e1', text: '#0b1512', muted: '#56675f', line: '#c8d2ca', accent: '#1f8f72', markBody: '#1f8f72', markDot: '#0b1512' },
  signal: { background: '#b6f03c', shape: '#ade534', text: '#08130f', muted: '#34501d', line: '#8cc327', accent: '#08130f', markBody: '#08130f', markDot: '#08130f' },
}

/** What one wallpaper says. */
export interface Plate {
  /** Small line above the name, e.g. "HP". May be empty. */
  kicker: string
  /** The name or number. */
  title: string
  /** Position in the set, e.g. "07 / 24". May be empty. */
  index: string
  /** Up to three short facts; the first two share a row. */
  details: string[]
}

export interface Look {
  theme: Theme
  /** The mark, very large and faint, behind the text. */
  shape: boolean
  details: boolean
}

export const defaultLook = (): Look => ({ theme: 'night', shape: true, details: true })

/** `count` numbers from `start`, padded to `digits` or to the longest. */
export function sequence(count: number, start: number, digits: number): string[] {
  const first = Math.max(0, Math.floor(start))
  const width = Math.max(1, Math.min(6, Math.floor(digits)), String(first + count - 1).length)
  return Array.from({ length: Math.max(0, count) }, (_, i) => String(first + i).padStart(width, '0'))
}

/** Breaks text into 1 to 3 lines with the shortest longest line, at spaces only. */
export function breakLines(text: string, measure: (s: string) => number, lines: number): string[] {
  const words = text.trim().split(/\s+/).filter(Boolean)
  if (lines <= 1 || words.length <= 1) return [words.join(' ')]
  let best: string[] = [words.join(' ')]
  let bestWidth = Infinity
  const n = Math.min(lines, words.length)
  // Few words on a wallpaper: trying every split is cheap.
  const tryFrom = (from: number, left: number, acc: string[]): void => {
    if (left === 1) {
      const all = [...acc, words.slice(from).join(' ')]
      const width = Math.max(...all.map(measure))
      if (width < bestWidth) [best, bestWidth] = [all, width]
      return
    }
    for (let end = from + 1; end <= words.length - left + 1; end++) tryFrom(end, left - 1, [...acc, words.slice(from, end).join(' ')])
  }
  tryFrom(0, n, [])
  return best
}

export interface TitleFit {
  lines: string[]
  size: number
}

/** Height of a title block in font sizes: caps of the first line plus the following lines. */
const CAP = 0.72
const LEADING = 0.94

/**
 * The largest title that fits `width` × `height`, at most `max`. `measure` gives the width of
 * a line at size 1, including the dot after the last line.
 */
export function fitTitle(text: string, measure: (s: string, last: boolean) => number, width: number, height: number, max: number): TitleFit {
  let best: TitleFit = { lines: [text], size: 0 }
  for (let n = 1; n <= 3; n++) {
    const lines = breakLines(text, (s) => measure(s, false), n)
    if (n > 1 && lines.length < n) break
    const wide = Math.max(...lines.map((l, i) => measure(l, i === lines.length - 1)))
    const size = Math.min(max, width / Math.max(wide, 0.01), height / (CAP + LEADING * (lines.length - 1)))
    // A line more only when it makes the name clearly larger.
    if (size > best.size * 1.12) best = { lines, size }
  }
  return best
}

const DISPLAY = '"Space Grotesk Variable", "Space Grotesk", sans-serif'
const MONO = '"JetBrains Mono Variable", "JetBrains Mono", monospace'

/** Loads the fonts the canvas needs; a canvas does not wait for them on its own. */
export async function loadFonts(): Promise<void> {
  if (typeof document === 'undefined' || !document.fonts) return
  await Promise.all([`600 100px ${DISPLAY}`, `500 100px ${DISPLAY}`, `500 100px ${MONO}`].map((f) => document.fonts.load(f).catch(() => [])))
}

export interface Art {
  /** The lettering of the logo. */
  wordmark: CanvasImageSource & { width: number; height: number }
}

export function drawWallpaper(ctx: CanvasRenderingContext2D, w: number, h: number, plate: Plate, look: Look, art: Art): void {
  const p = PALETTES[look.theme]
  const u = w / 1080
  const margin = 88 * u
  ctx.save()
  ctx.fillStyle = p.background
  ctx.fillRect(0, 0, w, h)

  if (look.shape) {
    // Bleeds off the right and the bottom, so it reads as a shape rather than a second logo.
    // Its dot lands below the facts, among the icons of the home screen.
    drawMark(ctx, w * 0.5, h * 0.34, h * 0.8, p.shape, p.shape)
  }

  // Head: mark and lettering as in BrandLogo, the position in the set on the right.
  // Below the search bar or date that most launchers keep at the top.
  const top = Math.max(h * 0.155, 280 * u)
  const markHeight = 66 * u
  const markWidth = drawMark(ctx, margin, top, markHeight, p.markBody, p.markDot)
  const k = markHeight / 24
  const wordWidth = 117 * k
  const wordHeight = (wordWidth * art.wordmark.height) / art.wordmark.width
  tinted(ctx, art.wordmark, margin + markWidth + 10 * k, top + markHeight + 6.5 * k - wordHeight, wordWidth, wordHeight, p.text)
  if (plate.index) {
    ctx.font = `500 ${30 * u}px ${MONO}`
    ctx.fillStyle = p.muted
    ctx.textAlign = 'right'
    ctx.textBaseline = 'middle'
    ctx.fillText(plate.index, w - margin, top + markHeight / 2)
  }

  // Name: as large as the space allows, set tight, with the dot of the mark as a full stop.
  const baseline = h * 0.6
  const room = { width: w - 2 * margin, height: baseline - h * 0.29 }
  ctx.font = `600 100px ${DISPLAY}`
  const tracking = -0.035
  const lineWidth = (s: string): number => (ctx.measureText(s).width + tracking * 100 * Math.max(0, [...s].length - 1)) / 100
  const dotGap = 0.035
  const dotRadius = 0.066
  const fit = fitTitle(plate.title.trim() || ' ', (s, last) => lineWidth(s) + (last ? dotGap + dotRadius * 2 : 0), room.width, room.height, 760 * u)
  const size = fit.size
  ctx.font = `600 ${size}px ${DISPLAY}`
  ctx.letterSpacing = `${tracking * size}px`
  ctx.fillStyle = p.text
  ctx.textAlign = 'left'
  ctx.textBaseline = 'alphabetic'
  const first = baseline - LEADING * size * (fit.lines.length - 1)
  let end = margin
  fit.lines.forEach((line, i) => {
    // The ink, not the advance, starts at the margin: a "1" has a long flag, a "0" a wide bearing.
    const m = ctx.measureText(line)
    const x = margin + m.actualBoundingBoxLeft
    ctx.fillText(line, x, first + i * LEADING * size)
    end = x + m.actualBoundingBoxRight
  })
  ctx.fillStyle = p.accent
  ctx.beginPath()
  ctx.arc(end + (dotGap + dotRadius) * size, baseline - dotRadius * size, dotRadius * size, 0, Math.PI * 2)
  ctx.fill()
  ctx.letterSpacing = '0px'

  if (plate.kicker.trim()) {
    ctx.font = `500 ${52 * u}px ${DISPLAY}`
    ctx.fillStyle = p.accent
    ctx.fillText(plate.kicker.trim(), margin, first - CAP * size - 44 * u)
  }

  // Foot: a rule and the facts, in the type of a label.
  if (look.details) {
    const rule = baseline + 72 * u
    ctx.fillStyle = p.line
    ctx.fillRect(margin, rule, w - 2 * margin, Math.max(1, 3 * u))
    ctx.font = `500 ${30 * u}px ${MONO}`
    ctx.fillStyle = p.muted
    ctx.textBaseline = 'top'
    const half = (w - 2 * margin) / 2 - 16 * u
    const [a = '', b = '', c = ''] = plate.details
    ctx.textAlign = 'left'
    ctx.fillText(clip(ctx, a, b ? half : w - 2 * margin), margin, rule + 36 * u)
    ctx.textAlign = 'right'
    if (b) ctx.fillText(clip(ctx, b, half), w - margin, rule + 36 * u)
    ctx.textAlign = 'left'
    if (c) ctx.fillText(clip(ctx, c, w - 2 * margin), margin, rule + 84 * u)
  }
  ctx.restore()
}

/** Draws the mark with its top left at x, y. Returns its width. */
function drawMark(ctx: CanvasRenderingContext2D, x: number, y: number, height: number, body: string, dot: string): number {
  const [vx, vy, vw, vh] = BRAND_MARK.viewBox
  const scale = height / vh
  ctx.save()
  ctx.translate(x, y)
  ctx.scale(scale, scale)
  ctx.translate(-vx, -vy)
  ctx.fillStyle = body
  ctx.fill(new Path2D(BRAND_MARK.body), 'evenodd')
  ctx.fillStyle = dot
  ctx.beginPath()
  ctx.arc(BRAND_MARK.dot.cx, BRAND_MARK.dot.cy, BRAND_MARK.dot.r, 0, Math.PI * 2)
  ctx.fill()
  ctx.restore()
  return vw * scale
}

/** Draws an image as a mask filled with one colour. */
function tinted(ctx: CanvasRenderingContext2D, image: CanvasImageSource, x: number, y: number, w: number, h: number, color: string): void {
  const c = document.createElement('canvas')
  c.width = Math.max(1, Math.ceil(w))
  c.height = Math.max(1, Math.ceil(h))
  const m = c.getContext('2d')
  if (!m) return
  m.drawImage(image, 0, 0, c.width, c.height)
  m.globalCompositeOperation = 'source-in'
  m.fillStyle = color
  m.fillRect(0, 0, c.width, c.height)
  ctx.drawImage(c, x, y, w, h)
}

function clip(ctx: CanvasRenderingContext2D, text: string, width: number): string {
  if (ctx.measureText(text).width <= width) return text
  let s = text
  while (s.length > 1 && ctx.measureText(`${s}…`).width > width) s = s.slice(0, -1)
  return `${s}…`
}

export const MODES = ['sequence', 'custom'] as const
export type Mode = (typeof MODES)[number]

export interface PlateSettings {
  mode: Mode
  kicker: string
  start: number
  digits: number
  /** Text per device id in custom mode; missing ones use the device name. */
  custom: Record<string, string>
}

export const defaultPlateSettings = (): PlateSettings => ({ mode: 'sequence', kicker: 'HP', start: 1, digits: 2, custom: {} })

export interface PlateDevice {
  id: string
  name: string
  model: string | null
  android: string | null
}

/** One plate per device, numbered in the given order. */
export function platesFor(devices: PlateDevice[], s: PlateSettings): Plate[] {
  const numbers = sequence(devices.length, s.start, s.digits)
  return devices.map((d, i) => {
    const custom = s.mode === 'custom'
    return {
      kicker: s.kicker,
      title: custom ? (s.custom[d.id]?.trim() || d.name) : (numbers[i] ?? ''),
      index: custom ? '' : `${numbers[i]} / ${numbers.at(-1)}`,
      details: [d.model ?? '', d.id, d.android ? `Android ${d.android}` : ''].filter(Boolean),
    }
  })
}

let art: Promise<Art> | null = null

/** Fonts and the lettering, loaded once. */
export function loadArt(): Promise<Art> {
  art ??= Promise.all([
    loadFonts(),
    new Promise<HTMLImageElement>((resolve, reject) => {
      const img = new Image()
      img.onload = () => resolve(img)
      img.onerror = () => reject(new Error('wordmark'))
      img.src = BRAND_WORDMARK.url
    }),
  ]).then(([, wordmark]) => ({ wordmark }))
  art.catch(() => (art = null))
  return art
}

/** The wallpaper as a PNG in base64, at the size of the screen. */
export async function renderPng(plate: Plate, look: Look, width: number, height: number): Promise<string> {
  const a = await loadArt()
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('canvas')
  drawWallpaper(ctx, width, height, plate, look, a)
  const blob = await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('png'))), 'image/png'))
  const bytes = new Uint8Array(await blob.arrayBuffer())
  let text = ''
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return btoa(text)
}
