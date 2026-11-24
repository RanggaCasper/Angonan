<script setup lang="ts">
import { useT } from '#layers/core'
import { UiBadge } from '#layers/ui'
import { computed } from 'vue'
import { useSyncStore } from '../stores/sync'

const props = defineProps<{ id: string }>()
const t = useT('sync')
const sync = useSyncStore()
const isMaster = computed(() => sync.state.active && sync.state.master === props.id)
const target = computed(() => (sync.state.active ? sync.targetById.get(props.id) : undefined))
const tone = computed(() => {
  switch (target.value?.status) {
    case 'ok':
      return 'teal' as const
    case 'rotationMismatch':
      return 'beacon' as const
    default:
      return 'danger' as const
  }
})
</script>

<template>
  <UiBadge v-if="isMaster" tone="lime" solid>{{ t('badge.master') }}</UiBadge>
  <UiBadge v-else-if="target" :tone="tone" solid>{{ t(`badge.${target.status}`) }}</UiBadge>
</template>
