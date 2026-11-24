<script setup lang="ts">
import { useT } from '#layers/core'
import { UiBadge } from '#layers/ui'
import { useAutomationStore } from '../stores/automation'

defineProps<{ id: string }>()
const t = useT('automation')
const automation = useAutomationStore()
</script>

<template>
  <UiBadge v-if="automation.recorder.device === id" tone="beacon" solid>{{ t('badge.recording') }}</UiBadge>
  <UiBadge v-else-if="automation.busyDevices.has(id)" tone="beacon" solid>{{ t('badge.running') }}</UiBadge>
</template>
