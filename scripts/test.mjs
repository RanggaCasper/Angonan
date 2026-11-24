// Vitest loads itself twice when the drive letter is lower case ("f:\"), which
// is how VS Code opens folders. Start it from the canonical path instead.
import { spawnSync } from 'node:child_process'
import { realpathSync } from 'node:fs'
import path from 'node:path'

let cwd = realpathSync.native(path.resolve(import.meta.dirname, '..'))
if (process.platform === 'win32') cwd = cwd[0].toUpperCase() + cwd.slice(1)
const cli = path.join(cwd, 'node_modules/vitest/vitest.mjs')
const r = spawnSync(process.execPath, [cli, ...(process.argv.length > 2 ? process.argv.slice(2) : ['run'])], { cwd, stdio: 'inherit' })
process.exit(r.status ?? 1)
