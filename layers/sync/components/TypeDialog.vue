<script setup lang="ts">
import { errorText, isModuleEnabled, useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiButton, UiDialog, UiField, UiStatus } from '#layers/ui'
import { computed, onMounted, ref } from 'vue'
import type { TextResult } from '../generated/sync'
import { useSyncStore } from '../stores/sync'

const props = defineProps<{ targets: string[] }>()
const emit = defineEmits<{ close: [] }>()
const t = useT('sync')
const devices = useDevicesStore()
const sync = useSyncStore()
const hasTemplates = isModuleEnabled('templates')

// The selection may change behind the dialog; the text goes where it was meant to go.
const targets = [...props.targets]
const text = ref('')
const name = ref('')
const editing = ref<number | null>(null)
const sentCount = computed(() => sync.results.filter((r) => r.status === 'sent').length)

onMounted(() => {
  sync.results = []
  if (hasTemplates) void sync.loadTemplates()
})

function pick(event: Event): void {
  const id = Number((event.target as HTMLSelectElement).value)
  const found = sync.templates.find((x) => x.id === id)
  editing.value = found?.id ?? null
  name.value = found?.name ?? ''
  if (found) text.value = found.body
}

async function save(): Promise<void> {
  const known = new Set(sync.templates.map((x) => x.id))
  if (!(await sync.saveTemplate(editing.value, name.value, text.value))) return
  editing.value ??= sync.templates.find((x) => !known.has(x.id))?.id ?? null
}

async function remove(): Promise<void> {
  if (editing.value === null || !(await sync.removeTemplate(editing.value))) return
  editing.value = null
  name.value = ''
}

function tone(r: TextResult) {
  return r.status === 'sent' ? 'lime' : r.status === 'manualPaste' ? 'beacon' : 'danger'
}
</script>

<template>
  <UiDialog :title="t('typeTitle', { n: targets.length })" :close-label="t('close')" width="600px" @close="emit('close')">
    <UiField v-slot="{ id }" :label="t('text')" :hint="t('textHint')">
      <textarea :id="id" v-model="text" autofocus rows="5" />
    </UiField>
    <div v-if="hasTemplates" class="templates">
      <UiField v-slot="{ id }" :label="t('template')">
        <select :id="id" :value="editing ?? ''" @change="pick">
          <option value="">{{ t('templateNone') }}</option>
          <option v-for="x in sync.templates" :key="x.id" :value="x.id">{{ x.name }}</option>
        </select>
      </UiField>
      <UiField v-slot="{ id }" :label="t('templateName')">
        <input :id="id" v-model="name" maxlength="80" />
      </UiField>
      <UiButton :disabled="!name.trim() || !text" @click="save">{{ editing === null ? t('templateSave') : t('templateUpdate') }}</UiButton>
      <UiButton v-if="editing !== null" variant="danger" @click="remove">{{ t('templateRemove') }}</UiButton>
    </div>
    <div v-if="sync.results.length" class="results" aria-live="polite">
      <strong>{{ t('resultSummary', { n: sentCount, total: sync.results.length }) }}</strong>
      <ul>
        <li v-for="r in sync.results" :key="r.id">
          <span>{{ devices.nameOf(r.id) }}</span>
          <UiStatus :tone="tone(r)" :label="r.error ? errorText(r.error) : t(`result.${r.status}`)" />
        </li>
      </ul>
    </div>
    <template #actions>
      <UiButton variant="solid" :disabled="!text || sync.typing || !targets.length" @click="sync.typeText(targets, text)">
        {{ sync.typing ? t('sending') : t('send', { n: targets.length }) }}
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.templates {
  display: grid;
  grid-template-columns: 1fr 1fr auto auto;
  align-items: end;
  gap: 8px;
}
.results {
  display: grid;
  gap: 6px;
}
ul {
  display: grid;
  gap: 4px;
  max-height: 180px;
  margin: 0;
  padding: 0;
  overflow: auto;
  list-style: none;
}
li {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  padding: 4px 8px;
  border-radius: 6px;
  background: var(--surface);
}
</style>
