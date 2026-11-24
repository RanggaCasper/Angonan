import { contribute, isTauri, registerMessages } from '#layers/core'
import { registerDeviceFilter, registerDeviceNames, registerDeviceSets } from '#layers/devices'
import { defineNuxtPlugin } from '#app'
import type { Pinia } from 'pinia'
import DeviceTags from '../components/DeviceTags.vue'
import GroupsPanel from '../components/GroupsPanel.vue'
import LabelBadges from '../components/LabelBadges.vue'
import en from '../locales/en.json'
import id from '../locales/id.json'
import { useGroupsStore } from '../stores/groups'

export default defineNuxtPlugin({
  name: 'layer:groups',
  dependsOn: ['pinia'],
  setup(nuxt) {
    registerMessages('groups', { id, en })
    contribute('devices.sidebar', 'groups', { component: GroupsPanel })
    contribute('devices.details', 'groups', { component: DeviceTags })
    contribute('devices.tile.badge', 'groups', { component: LabelBadges }, 50)
    const store = useGroupsStore(nuxt.$pinia as Pinia)
    registerDeviceSets(() => store.groups)
    registerDeviceNames((device) => store.aliasOf(device))
    registerDeviceFilter('groups', (device) => store.activeMembers?.has(device.id) ?? true)
    if (isTauri()) void store.start()
  },
})
