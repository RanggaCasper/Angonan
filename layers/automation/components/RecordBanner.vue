<script setup lang="ts">
import { useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { computed, ref } from 'vue'
import { clockText } from '../src/timing'
import { useAutomationStore } from '../stores/automation'

const props = defineProps<{ id: string }>()
const t = useT('automation')
const automation = useAutomationStore()
const name = ref('')
const recording = computed(() => automation.recorder.device === props.id)
const playing = computed(() => automation.busyDevices.has(props.id))

async function save(): Promise<void> {
  if (name.value.trim() && (await automation.recordStop(name.value))) name.value = ''
}
</script>

<template>
  <form v-if="recording" class="banner" role="status" @submit.prevent="save">
    <strong>● {{ t('recording') }}</strong>
    <span class="num">{{ t('macroInfo', { steps: automation.recorder.steps, time: clockText(automation.recorder.durationMs) }) }}</span>
    <input v-model="name" maxlength="80" :placeholder="t('macroName')" :aria-label="t('macroName')" />
    <UiButton size="s" variant="solid" :disabled="!name.trim()" @click="save">{{ t('save') }}</UiButton>
    <UiButton size="s" @click="automation.recordStop(null)">{{ t('discard') }}</UiButton>
  </form>
  <div v-else-if="playing" class="banner" role="status"><strong>▶ {{ t('playing') }}</strong></div>
</template>

<style scoped>
.banner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
  padding: 6px 10px;
  background: color-mix(in srgb, var(--beacon) 16%, var(--panel));
  border-bottom: 2px solid var(--beacon);
}
strong {
  color: var(--beacon);
}
input {
  flex: 1;
  min-width: 120px;
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
  user-select: text;
}
</style>
