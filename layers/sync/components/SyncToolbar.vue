<script setup lang="ts">
import { useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiButton } from '#layers/ui'
import { useSyncStore } from '../stores/sync'

const t = useT('sync')
const devices = useDevicesStore()
const sync = useSyncStore()

function toggle(): void {
  if (sync.state.active) void sync.stop()
  else void sync.begin(devices.selectedOnline)
}
</script>

<template>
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
</template>
