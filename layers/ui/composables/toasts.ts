import { readonly, ref } from 'vue'

export type ToastKind = 'info' | 'success' | 'warning' | 'error'
export interface Toast {
  id: number
  kind: ToastKind
  message: string
  detail?: string
}

const MAX = 4
const LIFETIME: Record<ToastKind, number> = { info: 4000, success: 4000, warning: 6000, error: 9000 }

const toasts = ref<Toast[]>([])
let next = 1

export function dismissToast(id: number): void {
  toasts.value = toasts.value.filter((t) => t.id !== id)
}

export function showToast(kind: ToastKind, message: string, detail?: string): number {
  // The same message again only restarts its time.
  toasts.value = toasts.value.filter((t) => t.message !== message || t.kind !== kind)
  const id = next++
  toasts.value = [...toasts.value, detail === undefined ? { id, kind, message } : { id, kind, message, detail }].slice(-MAX)
  setTimeout(() => dismissToast(id), LIFETIME[kind])
  return id
}

export function useToasts() {
  return readonly(toasts)
}
