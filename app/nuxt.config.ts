import { readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { BASE_LAYERS, enabledLayers } from '../scripts/modules.mjs'

const dir = (p: string) => fileURLToPath(new URL(p, import.meta.url))

// rootDir is app/, not the repository: Nuxt loads every folder in <rootDir>/layers
// and offers no way to turn one off.
export default defineNuxtConfig({
  compatibilityDate: '2026-11-01',
  ssr: false,
  srcDir: 'src',
  extends: enabledLayers().map((l) => `../layers/${l}`),
  modules: ['@pinia/nuxt'],
  imports: { autoImport: false },
  components: { dirs: [] },
  // Disabled layers keep their alias so that `import type` still resolves.
  alias: Object.fromEntries(readdirSync(dir('../layers')).map((l) => [`#layers/${l}`, dir(`../layers/${l}`)])),
  runtimeConfig: { public: { optionalLayers: enabledLayers().filter((l) => !BASE_LAYERS.includes(l)) } },
  devtools: { enabled: false },
  telemetry: false,
  router: { options: { hashMode: false } },
  app: {
    head: { title: 'Angonan', htmlAttrs: { lang: 'id' }, meta: [{ name: 'color-scheme', content: 'dark' }] },
    pageTransition: false,
  },
  experimental: { payloadExtraction: false, appManifest: false },
  nitro: {
    // Lets builds continue while another program holds app/.output open.
    ...(process.env.ANGONAN_WEB_OUT ? { output: { dir: process.env.ANGONAN_WEB_OUT } } : {}),
    prerender: { routes: ['/', '/control', '/settings', '/batch', '/automation'], crawlLinks: false, failOnError: false },
  },
  vite: {
    clearScreen: false,
    server: { strictPort: true, fs: { allow: [dir('..')] } },
    build: { target: 'es2022' },
    worker: { format: 'es' },
  },
})
