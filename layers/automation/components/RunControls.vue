<script setup lang="ts">
import { useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiButton } from '#layers/ui'
import { ref } from 'vue'
import type { Source } from '../generated/automation'
import { useAutomationStore } from '../stores/automation'

const props = defineProps<{ source: Source | null; adjustable?: boolean }>()
const emit = defineEmits<{ started: [runId: number] }>()
const t = useT('automation')
const devices = useDevicesStore()
const automation = useAutomationStore()
const loops = ref(1)
const speed = ref(1)

async function start(): Promise<void> {
  if (!props.source) return
  const run = await automation.run({ source: props.source, targets: devices.selectedOnline, loops: loops.value, speed: speed.value })
  if (run) emit('started', run.id)
}
</script>

<template>
  <div class="controls">
    <label>{{ t('loops') }} <input v-model.number="loops" type="number" min="1" max="10000" /></label>
    <label v-if="adjustable">
      {{ t('speed') }}
      <select v-model.number="speed">
        <option v-for="s in [0.5, 1, 1.5, 2]" :key="s" :value="s">{{ s }}×</option>
      </select>
    </label>
    <UiButton variant="solid" :disabled="!source || !devices.selectedOnline.length" :title="devices.selectedOnline.length ? '' : t('selectFirst')" @click="start">
      {{ devices.selectedOnline.length ? t('runOn', { n: devices.selectedOnline.length }) : t('selectFirst') }}
    </UiButton>
  </div>
</template>

<style scoped>
.controls {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}
label {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-2);
  font-size: 13px;
}
input,
select {
  height: 34px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
}
input {
  width: 76px;
}
</style>
