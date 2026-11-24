<script setup lang="ts">
import { useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { computed, defineAsyncComponent, ref } from 'vue'
import { EXAMPLES, REFERENCE } from '../src/examples'
import { useAutomationStore } from '../stores/automation'
import RunControls from './RunControls.vue'

// The editor is large and only needed here.
const CodeEditor = defineAsyncComponent(() => import('./CodeEditor.vue'))

const emit = defineEmits<{ started: [runId: number] }>()
const t = useT('automation')
const automation = useAutomationStore()
const current = ref<number | null>(null)
const name = ref('')
const code = ref<string>(EXAMPLES[0].code)
const removing = ref(false)
const saved = computed(() => automation.scripts.find((s) => s.id === current.value))
const dirty = computed(() => (saved.value ? saved.value.code !== code.value || saved.value.name !== name.value : code.value.trim() !== ''))

function open(id: number | null): void {
  const s = automation.scripts.find((x) => x.id === id)
  current.value = s?.id ?? null
  name.value = s?.name ?? ''
  code.value = s?.code ?? EXAMPLES[0].code
  removing.value = false
}

function example(event: Event): void {
  const select = event.target as HTMLSelectElement
  const found = EXAMPLES.find((e) => e.key === select.value)
  select.value = ''
  if (!found) return
  // Examples never overwrite a saved script.
  current.value = null
  name.value = t(`example.${found.key}`)
  code.value = found.code
}

async function save(): Promise<void> {
  const id = await automation.saveScript(current.value, name.value, code.value)
  if (id !== undefined) current.value = id
}

async function remove(): Promise<void> {
  if (!removing.value) removing.value = true
  else if (current.value !== null && (await automation.removeScript(current.value))) open(null)
}
</script>

<template>
  <div class="tab">
    <aside>
      <UiButton size="s" @click="open(null)">{{ t('newScript') }}</UiButton>
      <button v-for="s in automation.scripts" :key="s.id" type="button" class="item" :class="{ on: s.id === current }" @click="open(s.id)">{{ s.name }}</button>
      <h3>{{ t('reference') }}</h3>
      <dl>
        <template v-for="[call, key] in REFERENCE" :key="key">
          <dt class="mono selectable">{{ call }}</dt>
          <dd class="muted">{{ t(`ref.${key}`) }}</dd>
        </template>
      </dl>
    </aside>
    <div class="main">
      <div class="bar">
        <input v-model="name" maxlength="80" :placeholder="t('scriptName')" :aria-label="t('scriptName')" />
        <select :aria-label="t('examples')" @change="example">
          <option value="">{{ t('examples') }}</option>
          <option v-for="e in EXAMPLES" :key="e.key" :value="e.key">{{ t(`example.${e.key}`) }}</option>
        </select>
        <UiButton :disabled="!name.trim() || !dirty" @click="save">{{ t('save') }}</UiButton>
        <UiButton v-if="current !== null" variant="danger" @click="remove">{{ removing ? t('removeConfirm') : t('remove') }}</UiButton>
      </div>
      <CodeEditor v-model="code" :label="t('editor')" />
      <RunControls :source="code.trim() ? { kind: 'code', code } : null" @started="emit('started', $event)" />
    </div>
  </div>
</template>

<style scoped>
.tab {
  display: grid;
  grid-template-columns: 250px minmax(0, 1fr);
  gap: 16px;
  height: 100%;
  min-height: 0;
}
aside {
  display: grid;
  align-content: start;
  gap: 4px;
  min-height: 0;
  overflow-y: auto;
}
.item {
  padding: 7px 10px;
  border: 0;
  border-radius: 6px;
  background: none;
  text-align: left;
  cursor: pointer;
}
.item:hover {
  background: var(--panel-2);
}
.on {
  background: var(--console);
  box-shadow: inset 3px 0 0 var(--teal);
}
h3 {
  margin-top: 14px;
  font-size: 13px;
}
dl {
  margin: 0;
  font-size: 12px;
}
dt {
  margin-top: 8px;
  overflow-wrap: anywhere;
}
dd {
  margin: 0;
}
.main {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  gap: 10px;
  min-height: 0;
}
.bar {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.bar input,
.bar select {
  height: 34px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
}
.bar input {
  flex: 1;
  min-width: 140px;
}
</style>
