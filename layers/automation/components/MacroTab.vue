<script setup lang="ts">
import { useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { ref } from 'vue'
import { clockText } from '../src/timing'
import { useAutomationStore } from '../stores/automation'
import RunControls from './RunControls.vue'

const emit = defineEmits<{ started: [runId: number] }>()
const t = useT('automation')
const automation = useAutomationStore()
const renaming = ref<number | null>(null)
const name = ref('')
const removing = ref<number | null>(null)

async function rename(): Promise<void> {
  if (renaming.value !== null && (await automation.renameMacro(renaming.value, name.value))) renaming.value = null
}

function remove(id: number): void {
  if (removing.value !== id) removing.value = id
  else {
    removing.value = null
    void automation.removeMacro(id)
  }
}
</script>

<template>
  <div class="tab">
    <p class="muted">{{ t('recordHint') }}</p>
    <p v-if="!automation.macros.length" class="muted">{{ t('noMacros') }}</p>
    <article v-for="m in automation.macros" :key="m.id">
      <form v-if="renaming === m.id" @submit.prevent="rename">
        <input v-model="name" maxlength="80" :aria-label="t('name')" />
        <UiButton size="s" variant="solid" @click="rename">{{ t('save') }}</UiButton>
      </form>
      <div v-else class="title">
        <strong>{{ m.name }}</strong>
        <span class="muted num">{{ t('macroInfo', { steps: m.steps, time: clockText(m.durationMs) }) }}</span>
      </div>
      <RunControls :source="{ kind: 'macro', id: m.id }" adjustable @started="emit('started', $event)" />
      <UiButton size="s" @click="((renaming = m.id), (name = m.name))">{{ t('rename') }}</UiButton>
      <UiButton size="s" variant="danger" @click="remove(m.id)">{{ removing === m.id ? t('removeConfirm') : t('remove') }}</UiButton>
    </article>
  </div>
</template>

<style scoped>
.tab {
  display: grid;
  align-content: start;
  gap: 10px;
}
p {
  margin: 0;
}
article {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--panel);
}
.title,
form {
  flex: 1;
  min-width: 180px;
}
.title {
  display: grid;
}
form {
  display: flex;
  gap: 6px;
}
form input {
  flex: 1;
  min-width: 0;
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
}
</style>
