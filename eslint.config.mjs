import boundaries from 'eslint-plugin-boundaries'
import vue from 'eslint-plugin-vue'
import { readdirSync } from 'node:fs'
import ts from 'typescript-eslint'
import vueParser from 'vue-eslint-parser'

/** Layers that others may use at runtime; every other layer is an optional feature. */
const SHARED = ['core', 'ui', 'devices']
const LAYERS = readdirSync(new URL('./layers', import.meta.url))

const to = (...types) => ({ to: { element: { types } } })
const from = (type) => ({ element: { type } })

const TAURI_ONLY = 'Panggil backend lewat generated/ atau #layers/core.'

/** What each kind of module may import. Fixtures use the same rules. */
export const moduleRules = {
  // Who may depend on whom.
  'boundaries/dependencies': [
    'error',
    {
      default: 'disallow',
      message: 'Modul "{{ from.element.types.[0] }}" tidak boleh bergantung pada "{{ to.element.types.[0] }}".',
      policies: [
        { from: from('shell'), allow: to('core', 'ui') },
        { from: from('ui'), allow: to('core') },
        { from: from('devices'), allow: to('core', 'ui') },
        { from: from('feature'), allow: to('core', 'ui', 'devices') },
        // Optional features may know each other's types, never their code.
        { from: from('feature'), allow: { to: { element: { type: 'feature' } }, dependency: { kind: 'type' } } },
      ],
    },
  ],
  'no-restricted-imports': [
    'error',
    {
      patterns: [
        { regex: '^#layers/(?!core/worker$)[^/]+/.+', message: 'Pakai API publik: import dari #layers/<nama>.' },
        { regex: `^(\\.\\./)+((layers|app|src-tauri)|(${LAYERS.join('|')})/(index|src|components|stores|composables|pages|plugins|workers|generated))(/|$|\\.)`, message: 'Import lintas modul harus lewat #layers/<nama>.' },
        { group: ['@tauri-apps/*'], message: TAURI_ONLY },
      ],
    },
  ],
  'no-restricted-syntax': [
    'error',
    {
      selector: 'TSModuleDeclaration[id.value=/^#layers\\/(?!core$)/]',
      message: 'Hanya #layers/core yang boleh diperluas (AppEvents, AppSlots).',
    },
    {
      selector: 'ImportExpression[source.value=/^#layers\\//]',
      message: 'Import dinamis antar layer tidak diperbolehkan.',
    },
  ],
}

export const moduleSettings = (prefix = '') => ({
  'import/resolver': { typescript: { project: './tsconfig.json' } },
  'boundaries/elements': [
    { type: 'shell', pattern: `${prefix}app/src` },
    ...SHARED.map((l) => ({ type: l, pattern: `${prefix}layers/${l}` })),
    { type: 'feature', pattern: `${prefix}layers/*`, capture: ['name'] },
  ],
})

export default ts.config(
  {
    ignores: ['**/node_modules/**', '**/.nuxt/**', '**/.output/**', '**/dist/**', '**/generated/**', 'src-tauri/**', 'spikes/**', 'third_party/**', 'tests/boundaries-fixtures/**'],
  },
  ...ts.configs.recommended,
  ...vue.configs['flat/recommended'],
  { files: ['**/*.vue'], languageOptions: { parser: vueParser, parserOptions: { parser: ts.parser } } },
  {
    rules: {
      'no-undef': 'off', // TypeScript checks this better
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_' }],
      '@typescript-eslint/no-empty-object-type': 'off',
      'vue/multi-word-component-names': 'off',
      'vue/max-attributes-per-line': 'off',
      'vue/singleline-html-element-content-newline': 'off',
      'vue/html-self-closing': 'off',
      'vue/require-default-prop': 'off',
      'vue/attributes-order': 'off',
    },
  },
  {
    files: ['layers/**/*.{ts,vue}', 'app/src/**/*.{ts,vue}'],
    plugins: { boundaries },
    settings: moduleSettings(),
    rules: moduleRules,
  },
  {
    // The only place that may wrap Tauri APIs.
    files: ['layers/core/src/**/*.ts'],
    rules: {
      'no-restricted-imports': ['error', { patterns: moduleRules['no-restricted-imports'][1].patterns.filter((p) => p.message !== TAURI_ONLY) }],
    },
  },
)
