import type { Component } from 'vue'

declare module '#layers/core' {
  interface AppEvents {
    /** The operator wants to control a device. */
    'devices:open': { id: string; name: string }
  }
  interface AppSlots {
    'devices.sidebar': { component: Component }
    'devices.toolbar': { component: Component }
    'devices.banner': { component: Component }
    /** Receives `id` and `device`. */
    'devices.tile.media': { component: Component }
    /** Receives `id`. */
    'devices.tile.badge': { component: Component }
    /** Receives `id`. */
    'devices.details': { component: Component }
  }
}

export { useDevicesStore } from './stores/devices'
export { DEVICE_DRAG_TYPE, readDraggedDevices } from './src/drag'
export { registerDeviceFilter, registerDeviceNames, registerDeviceSets, useDeviceSets, type DeviceSet } from './src/registry'
export { stateTone } from './src/state'
export type { AdbStatus, Device, DeviceState, Transport } from './generated/devices'
