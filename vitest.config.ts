import vue from '@vitejs/plugin-vue'
import path from 'node:path'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [vue()],
  resolve: {
    alias: [
      { find: '#layers/core/worker', replacement: path.resolve(import.meta.dirname, 'layers/core/worker.ts') },
      { find: /^#layers\/([^/]+)$/, replacement: path.resolve(import.meta.dirname, 'layers/$1/index.ts') },
    ],
  },
  test: { environment: 'happy-dom', include: ['layers/*/tests/**/*.test.ts', 'scripts/tests/**/*.test.ts'] },
})
