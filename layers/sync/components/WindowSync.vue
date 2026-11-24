<script setup lang="ts">
import { useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { computed } from 'vue'
import { useSyncStore } from '../stores/sync'

const props = defineProps<{ id: string }>()
const t = useT('sync')
const sync = useSyncStore()
const isMaster = computed(() => sync.state.active && sync.state.master === props.id)
const isTarget = computed(() => sync.state.active && sync.targetById.has(props.id))
</script>

<template>
  <div v-if="isMaster || isTarget" class="window" :class="{ master: isMaster }" role="status">
    <strong>{{ isMaster ? t('windowMaster', { n: sync.readyCount, total: sync.state.targets.length }) : t('windowTarget') }}</strong>
    <UiButton size="s" @click="sync.stop()">{{ t('stop') }}</UiButton>
  </div>
</template>

<style scoped>
.window {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 10px;
  border-bottom: 2px solid var(--teal);
  background: var(--panel);
}
.master {
  border-color: var(--lime);
  background: color-mix(in srgb, var(--lime) 14%, var(--panel));
}
.master strong {
  color: var(--lime);
}
</style>
