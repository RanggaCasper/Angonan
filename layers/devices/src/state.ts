import type { Tone } from '#layers/ui'
import type { DeviceState } from '../generated/devices'

const tones: Record<DeviceState, Tone> = {
  online: 'lime',
  unauthorized: 'beacon',
  offline: 'danger',
  unsupported: 'muted',
}

export function stateTone(state: DeviceState): Tone {
  return tones[state]
}
