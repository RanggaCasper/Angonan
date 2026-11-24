import type { Point01 } from '../generated/control'

export const META_SHIFT = 0x1
export const META_CTRL = 0x1000

/** Keys without text. Values are Android keycodes. */
const KEYCODES: Record<string, number> = {
  Enter: 66, NumpadEnter: 66, Backspace: 67, Delete: 112, Tab: 61, Escape: 111,
  ArrowUp: 19, ArrowDown: 20, ArrowLeft: 21, ArrowRight: 22,
  Home: 122, End: 123, PageUp: 92, PageDown: 93,
}

export function keycodeOf(code: string): number | null {
  return KEYCODES[code] ?? null
}

/** Keycode for Ctrl shortcuts; Ctrl+V is handled as a paste of the PC clipboard. */
export function shortcutOf(event: { code: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean }): number | null {
  if (!(event.ctrlKey || event.metaKey) || event.altKey) return null
  const m = /^Key([A-Z])$/.exec(event.code)
  if (!m || m[1] === 'V') return null
  return 29 + m[1]!.charCodeAt(0) - 65
}

export function metaOf(event: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }): number {
  return (event.shiftKey ? META_SHIFT : 0) | (event.ctrlKey || event.metaKey ? META_CTRL : 0)
}

/** The device keymap reliably types ASCII only; the rest goes through the clipboard. */
export function needsClipboard(text: string): boolean {
  return /[^\x20-\x7e\n]/.test(text)
}

/** Largest size with the video's aspect ratio inside a box. */
export function contain(box: { width: number; height: number }, video: { width: number; height: number }): { width: number; height: number } {
  if (!video.width || !video.height) return { width: box.width, height: box.height }
  const scale = Math.min(box.width / video.width, box.height / video.height)
  return { width: Math.floor(video.width * scale), height: Math.floor(video.height * scale) }
}

export function pointIn(rect: { left: number; top: number; width: number; height: number }, x: number, y: number): Point01 {
  const unit = (v: number, size: number): number => (size > 0 ? Math.min(1, Math.max(0, v / size)) : 0)
  return { x: unit(x - rect.left, rect.width), y: unit(y - rect.top, rect.height) }
}

/** Wheel movement in scroll steps. */
export function wheelSteps(event: { deltaX: number; deltaY: number; deltaMode: number }): { dx: number; dy: number } {
  const unit = event.deltaMode === 0 ? 100 : event.deltaMode === 1 ? 3 : 1
  const clamp = (v: number): number => Math.max(-4, Math.min(4, v)) || 0
  return { dx: clamp(event.deltaX / unit), dy: clamp(-event.deltaY / unit) }
}
