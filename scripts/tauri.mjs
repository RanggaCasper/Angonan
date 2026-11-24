// Runs the Tauri CLI with the cargo features of the enabled modules.
import { spawnSync } from 'node:child_process'
import path from 'node:path'
import { cargoFeatures, root } from './modules.mjs'

const [command, ...rest] = process.argv.slice(2)
const features = cargoFeatures().join(',')
const cli = path.join(root, 'node_modules/@tauri-apps/cli/tauri.js')
const out = process.env.ANGONAN_WEB_OUT
if (out) rest.push('--config', JSON.stringify({ build: { frontendDist: path.relative(path.join(root, 'src-tauri/app'), path.join(out, 'public')).split(path.sep).join('/') } }))
// Everything after -- goes to cargo.
const args = [cli, command, ...rest, '--', '--no-default-features', ...(features ? ['--features', features] : [])]
// The CLI finds the project in the working directory.
const r = spawnSync(process.execPath, args, { cwd: path.join(root, 'src-tauri/app'), stdio: 'inherit' })
process.exit(r.status ?? 1)
