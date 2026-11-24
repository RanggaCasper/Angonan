<script setup lang="ts">
import { useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiButton } from '#layers/ui'
import { computed } from 'vue'
import { useSyncStore } from '../stores/sync'

const t = useT('sync')
const devices = useDevicesStore()
const sync = useSyncStore()

const participants = computed(() => [sync.state.master, ...sync.state.targets.map((x) => x.id)].filter((id): id is string => id !== null))
const selectionDiffers = computed(() => {
  const wanted = devices.selectedOnline.filter((id) => id !== sync.state.master)
  const current = new Set(sync.state.targets.map((x) => x.id))
  return wanted.length > 0 && (wanted.length !== current.size || wanted.some((id) => !current.has(id)))
})
</script>

<template>
  <div v-if="sync.state.active" class="banner" role="status">
    <strong>{{ t('active') }}</strong>
    <label>
      {{ t('master') }}
      <select :value="sync.state.master" @change="sync.setMaster(($event.target as HTMLSelectElement).value)">
        <option v-for="id in participants" :key="id" :value="id">{{ devices.nameOf(id) }}</option>
      </select>
    </label>
    <span class="num">{{ t('ready', { n: sync.readyCount, total: sync.state.targets.length }) }}</span>
    <span class="spacer" />
    <UiButton v-if="selectionDiffers" size="s" @click="sync.setTargets(devices.selectedOnline)">{{ t('useSelection') }}</UiButton>
    <UiButton size="s" @click="sync.stop()">{{ t('stop') }}</UiButton>
  </div>
</template>

<style scoped>
.banner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 14px;
  padding: 7px 12px;
  background: color-mix(in srgb, var(--lime) 14%, var(--panel));
  border-bottom: 2px solid var(--lime);
}
strong {
  color: var(--lime);
}
label {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
select {
  max-width: 220px;
  height: 28px;
  padding: 0 6px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
}
.spacer {
  flex: 1;
}
</style>
