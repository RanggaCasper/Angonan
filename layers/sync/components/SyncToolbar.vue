<script setup lang="ts">
import { useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiButton } from '#layers/ui'
import { ref } from 'vue'
import { useSyncStore } from '../stores/sync'
import TypeDialog from './TypeDialog.vue'

const t = useT('sync')
const devices = useDevicesStore()
const sync = useSyncStore()
const dialog = ref(false)

function toggle(): void {
  if (sync.state.active) void sync.stop()
  else void sync.begin(devices.selectedOnline)
}
</script>

<template>
  <UiButton size="s" :disabled="!devices.selectedOnline.length" @click="dialog = true">
    {{ t('type', { n: devices.selectedOnline.length }) }}
  </UiButton>
  <UiButton
    size="s"
    :variant="sync.state.active ? 'active' : 'quiet'"
    :disabled="!sync.state.active && devices.selectedOnline.length < 2"
    :aria-pressed="sync.state.active"
    :title="t('toggleHint')"
    @click="toggle"
  >
    {{ sync.state.active ? t('on') : t('off') }}
  </UiButton>
  <TypeDialog v-if="dialog" :targets="devices.selectedOnline" @close="dialog = false" />
</template>
