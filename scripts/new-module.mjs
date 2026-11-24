// Creates a module skeleton that already passes lint, boundary checks and tests.
// pnpm new:module <nama> [--layer] [--crate]   (tanpa opsi: keduanya)
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { root } from './modules.mjs'

const [name, ...options] = process.argv.slice(2)
if (!/^[a-z][a-z0-9]*$/.test(name ?? '')) {
  console.error('Pemakaian: pnpm new:module <nama> [--layer] [--crate]   (nama: huruf kecil dan angka)')
  process.exit(1)
}
const both = !options.length
const pascal = name[0].toUpperCase() + name.slice(1)

function write(base, files) {
  if (existsSync(base)) {
    console.error(`${path.relative(root, base)} sudah ada`)
    process.exit(1)
  }
  for (const [file, text] of Object.entries(files)) {
    const target = path.join(base, file)
    mkdirSync(path.dirname(target), { recursive: true })
    writeFileSync(target, text)
  }
  console.log(`dibuat: ${path.relative(root, base)}`)
}

if (both || options.includes('--layer')) {
  write(path.join(root, 'layers', name), {
    'package.json': `{ "name": "@angonan/layer-${name}", "private": true, "type": "module", "main": "./index.ts" }\n`,
    'nuxt.config.ts': `// Auto-import stays off: every cross-layer use must be a visible import from #layers/*.
export default defineNuxtConfig({
  $meta: { name: '${name}' },
  srcDir: '.',
  imports: { scan: false },
  components: { dirs: [] },
})
`,
    'index.ts': `// Public API. Other modules import only from #layers/${name}.
export { use${pascal}Store } from './stores/${name}'
`,
    [`stores/${name}.ts`]: `import { defineStore } from 'pinia'
import { ref } from 'vue'

export const use${pascal}Store = defineStore('${name}', () => {
  const ready = ref(false)
  return { ready }
})
`,
    [`plugins/${name}.ts`]: `import { registerMessages } from '#layers/core'
import { defineNuxtPlugin } from '#app'
import en from '../locales/en.json'
import id from '../locales/id.json'

export default defineNuxtPlugin({
  name: 'layer:${name}',
  dependsOn: ['pinia'],
  setup() {
    registerMessages('${name}', { id, en })
    // contribute('devices.toolbar', '${name}', { component: ... })
  },
})
`,
    'locales/id.json': `{ "title": "${pascal}" }\n`,
    'locales/en.json': `{ "title": "${pascal}" }\n`,
    [`tests/${name}.test.ts`]: `import { createPinia, setActivePinia } from 'pinia'
import { expect, it } from 'vitest'
import { use${pascal}Store } from '../index'

it('starts empty', () => {
  setActivePinia(createPinia())
  expect(use${pascal}Store().ready).toBe(false)
})
`,
    'README.md': `# Layer ${name}

Tanggung jawab: (isi).

API publik: \`index.ts\`. Dependensi: core, ui, devices.
`,
  })
}

if (both || options.includes('--crate')) {
  write(path.join(root, 'src-tauri/crates', name), {
    'Cargo.toml': `[package]
name = "angonan-${name}"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
angonan-core.workspace = true
`,
    'src/lib.rs': `//! (isi)

use angonan_core::EventBus;

pub struct ${pascal}Service {
    bus: EventBus,
}

impl ${pascal}Service {
    pub fn new(bus: EventBus) -> Self {
        Self { bus }
    }

    pub fn bus(&self) -> &EventBus {
        &self.bus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_be_created() {
        let _ = ${pascal}Service::new(EventBus::new()).bus();
    }
}
`,
    'README.md': `# angonan-${name}

Tanggung jawab: (isi).

API publik: ${pascal}Service.

Dependensi: core.
`,
  })
}

console.log(`
Langkah berikutnya (lihat README, "Menambah modul"):
 1. angonan.modules.json dan scripts/modules.mjs: daftarkan "${name}"
 2. src-tauri/Cargo.toml [workspace.dependencies] dan src-tauri/app/Cargo.toml (feature + dep)
 3. src-tauri/app/src/plugins/${name}.rs, plugins/mod.rs, wiring.rs, build.rs, capabilities/default.json
 4. pnpm gen:bindings && pnpm lint && pnpm check:boundaries && pnpm test`)
