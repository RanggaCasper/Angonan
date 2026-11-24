import type { AppError } from '../generated/shell-app'
import { emit } from './bus'
import { i18n } from './i18n'

/** Anything thrown by a command becomes a typed error. */
export function toAppError(e: unknown): AppError {
  if (typeof e === 'object' && e !== null && 'code' in e && typeof e.code === 'string') return e as AppError
  return { code: 'internal', detail: e instanceof Error ? e.message : String(e) }
}

export function errorText(e: unknown): string {
  const error = toAppError(e)
  const key = `core.errors.${error.code}`
  return i18n.global.te(key) ? i18n.global.t(key, { ...error }) : i18n.global.t('core.errors.internal')
}

/** Logs an error and shows it to the operator. */
export function reportError(e: unknown): void {
  const error = toAppError(e)
  console.error(error)
  const detail = 'detail' in error ? error.detail : undefined
  emit('core:error', detail === undefined ? { message: errorText(error) } : { message: errorText(error), detail })
}
