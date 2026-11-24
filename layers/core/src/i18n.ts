import { createI18n } from 'vue-i18n'
import en from '../locales/en.json'
import id from '../locales/id.json'

export type Locale = 'id' | 'en'
type Messages = { [key: string]: string | Messages }

export const i18n = createI18n({
  legacy: false,
  locale: 'id',
  fallbackLocale: 'id',
  missingWarn: false,
  fallbackWarn: false,
  messages: { id: { core: id }, en: { core: en } } as Record<string, Record<string, Messages>>,
})

/** Adds the texts of a layer under its own namespace. */
export function registerMessages(namespace: string, messages: Record<Locale, Messages>): void {
  for (const locale of ['id', 'en'] as const) {
    i18n.global.mergeLocaleMessage(locale, { [namespace]: messages[locale] })
  }
}

/** Translator bound to one namespace. */
export function useT(namespace: string) {
  return (key: string, values: Record<string, unknown> = {}): string => i18n.global.t(`${namespace}.${key}`, values)
}

export function setLocale(locale: string): void {
  i18n.global.locale.value = locale === 'en' ? 'en' : 'id'
  document.documentElement.lang = i18n.global.locale.value
}
