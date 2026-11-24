import { invoke } from '@tauri-apps/api/core'
export const y = () => invoke('x')
