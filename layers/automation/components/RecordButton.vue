<script setup lang="ts">
import { useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { computed } from 'vue'
import { useAutomationStore } from '../stores/automation'

const props = defineProps<{ id: string }>()
const t = useT('automation')
const automation = useAutomationStore()
const other = computed(() => automation.recorder.device !== null && automation.recorder.device !== props.id)
</script>

<template>
  <UiButton v-if="automation.recorder.device !== id" size="s" :disabled="other" :title="other ? t('recordingElsewhere') : ''" @click="automation.recordStart(id)">
    {{ t('record') }}
  </UiButton>
</template>
