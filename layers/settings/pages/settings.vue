<script setup lang="ts">
import { appVersion, emit, reportError, saveSettings, useSettings, useT, type Settings } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiButton, UiField } from '#layers/ui'
import { computed, onMounted, ref, watch } from 'vue'
import { invalidFields, NUMBER_FIELDS, readNumber, writeNumber } from '../src/draft'
import { checkForUpdate, checkState, currentVersion, latest, openRelease } from '../src/update'

const t = useT('settings')
const current = useSettings()
const devices = useDevicesStore()
const draft = ref<Settings | null>(null)
const saving = ref(false)
const confirmRestart = ref(false)
const GROUPS = ['thumb', 'full', 'load', 'adb'] as const

const copy = (s: unknown): Settings => JSON.parse(JSON.stringify(s)) as Settings
watch(
  current,
  (s) => {
    if (s) draft.value = copy(s)
  },
  { immediate: true },
)
const dirty = computed(() => JSON.stringify(draft.value) !== JSON.stringify(current.value))
const invalid = computed(() => (draft.value ? invalidFields(draft.value) : []))

function setPath(value: string): void {
  if (draft.value) draft.value.adb.path = value.trim() || null
}

async function save(): Promise<void> {
  if (!draft.value) return
  saving.value = true
  try {
    await saveSettings(copy(draft.value))
    emit('core:notice', { kind: 'success', message: t('saved') })
  } catch (e) {
    reportError(e)
  } finally {
    saving.value = false
  }
}

onMounted(async () => {
  currentVersion.value ??= await appVersion()
})

const updateText = computed(() =>
  checkState.value === 'available' && latest.value ? t('update.available', { version: latest.value.version }) : t(`update.state.${checkState.value}`),
)

function restart(): void {
  if (!confirmRestart.value) {
    confirmRestart.value = true
    return
  }
  confirmRestart.value = false
  void devices.restartAdb()
}
</script>

<template>
  <div class="page">
    <form v-if="draft" @submit.prevent="save">
      <h1>{{ t('title') }}</h1>
      <section>
        <h2>{{ t('group.general') }}</h2>
        <UiField v-slot="{ id }" :label="t('language')">
          <select :id="id" v-model="draft.language">
            <option value="id">Bahasa Indonesia</option>
            <option value="en">English</option>
          </select>
        </UiField>
      </section>
      <section v-for="g in GROUPS" :key="g">
        <h2>{{ t(`group.${g}`) }}</h2>
        <p class="muted">{{ t(`groupHint.${g}`) }}</p>
        <div class="fields">
          <UiField
            v-for="f in NUMBER_FIELDS.filter((x) => x.group === g)"
            :key="f.path.join('.')"
            v-slot="{ id }"
            :label="t(`field.${f.path.at(-1)}`)"
            :hint="t('range', { min: f.min, max: f.max })"
          >
            <input
              :id="id"
              type="number"
              :min="f.min"
              :max="f.max"
              :step="f.step"
              :value="readNumber(draft, f.path)"
              :aria-invalid="invalid.includes(f)"
              @input="writeNumber(draft, f.path, ($event.target as HTMLInputElement).valueAsNumber)"
            />
          </UiField>
          <UiField v-if="g === 'adb'" v-slot="{ id }" :label="t('field.adbPath')" :hint="t('adbPathHint')">
            <input :id="id" class="mono" :value="draft.adb.path ?? ''" @input="setPath(($event.target as HTMLInputElement).value)" />
          </UiField>
        </div>
        <UiButton v-if="g === 'adb'" variant="danger" @click="restart">{{ confirmRestart ? t('restartConfirm') : t('restart') }}</UiButton>
      </section>
      <section>
        <h2>{{ t('group.update') }}</h2>
        <p class="muted">{{ t('update.current', { version: currentVersion ?? '-' }) }} · {{ updateText }}</p>
        <div class="row">
          <UiButton :disabled="checkState === 'checking' || !currentVersion" @click="checkForUpdate(false)">{{ t('update.check') }}</UiButton>
          <UiButton v-if="checkState === 'available'" variant="solid" @click="openRelease">{{ t('update.open') }}</UiButton>
        </div>
      </section>
      <section>
        <h2>{{ t('group.about') }}</h2>
        <p class="muted">{{ t('about') }}</p>
        <ul class="muted">
          <li>scrcpy-server 5.0.1, Copyright Genymobile &amp; Romain Vimont, Apache License 2.0</li>
          <li>Android SDK Platform-Tools (adb), Copyright The Android Open Source Project, Apache License 2.0</li>
          <li>Tauri, Nuxt, Vue, Pinia, SQLite, Space Grotesk, Inter, JetBrains Mono</li>
        </ul>
        <p class="muted">{{ t('licenses') }}</p>
      </section>
      <div class="actions">
        <UiButton variant="solid" :disabled="!dirty || saving || invalid.length > 0" @click="save">{{ t('save') }}</UiButton>
      </div>
    </form>
  </div>
</template>

<style scoped>
.page {
  height: 100%;
  overflow: auto;
}
form {
  display: grid;
  gap: 22px;
  max-width: 820px;
  margin: 0 auto;
  padding: 24px 20px 0;
}
h1 {
  font-size: 24px;
}
section {
  display: grid;
  gap: 12px;
  justify-items: start;
}
section > * {
  width: 100%;
}
section > button {
  width: auto;
}
h2 {
  font-size: 16px;
}
p {
  margin: -6px 0 0;
}
ul {
  margin: 0;
  padding-left: 18px;
}
.row {
  display: flex;
  gap: 8px;
}
.fields {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 14px;
}
input[aria-invalid='true'] {
  border-color: var(--danger) !important;
}
.actions {
  position: sticky;
  bottom: 0;
  display: flex;
  justify-content: flex-end;
  padding: 12px 0;
  background: var(--surface);
  border-top: 1px solid var(--line);
}
</style>
