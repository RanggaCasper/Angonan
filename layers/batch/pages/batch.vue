<script setup lang="ts">
import { pickFile, pickFolder, useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiButton, UiField, UiStatus } from '#layers/ui'
import { computed, reactive, ref } from 'vue'
import JobCard from '../components/JobCard.vue'
import { APP_FILES, emptyForm, KINDS, toSpec } from '../src/form'
import { useBatchStore } from '../stores/batch'

const t = useT('batch')
const devices = useDevicesStore()
const batch = useBatchStore()
const form = reactive(emptyForm())
const everyone = ref(false)
const confirming = ref(false)

const targets = computed(() => (everyone.value ? devices.all.filter((d) => d.state === 'online').map((d) => d.id) : devices.selectedOnline))
const spec = computed(() => toSpec(form))
/** Tasks that cannot be undone ask once more. */
const risky = computed(() => form.kind === 'uninstall' || form.kind === 'shell')

async function chooseFile(): Promise<void> {
  const file = await pickFile(t('chooseFile'), form.kind === 'installApk' ? APP_FILES : undefined)
  if (file) form.path = file
}

async function chooseFolder(): Promise<void> {
  const folder = await pickFolder(t('chooseFolder'))
  if (folder) form.localDir = folder
}

async function start(): Promise<void> {
  if (!spec.value || !targets.value.length) return
  if (risky.value && !confirming.value) {
    confirming.value = true
    return
  }
  confirming.value = false
  await batch.run(spec.value, targets.value, form.concurrency)
}

function selectKind(kind: (typeof KINDS)[number]): void {
  form.kind = kind
  form.path = ''
  confirming.value = false
}
</script>

<template>
  <div class="page">
    <form @submit.prevent="start">
      <h1>{{ t('title') }}</h1>
      <div class="kinds" role="group" :aria-label="t('task')">
        <UiButton v-for="k in KINDS" :key="k" size="s" :variant="form.kind === k ? 'solid' : 'quiet'" :aria-pressed="form.kind === k" @click="selectKind(k)">
          {{ t(`kind.${k}`) }}
        </UiButton>
      </div>

      <template v-if="form.kind === 'installApk' || form.kind === 'push'">
        <UiField v-slot="{ id }" :label="form.kind === 'push' ? t('file') : t('apk')" :hint="form.kind === 'push' ? undefined : t('apkHint')">
          <span class="row">
            <input :id="id" v-model="form.path" class="mono" />
            <UiButton @click="chooseFile">{{ t('choose') }}</UiButton>
          </span>
        </UiField>
        <label v-if="form.kind === 'installApk'" class="check"><input v-model="form.grant" type="checkbox" /> {{ t('grant') }}</label>
        <UiField v-else v-slot="{ id }" :label="t('remoteDir')">
          <input :id="id" v-model="form.remoteDir" class="mono" />
        </UiField>
      </template>
      <UiField v-else-if="form.kind === 'uninstall' || form.kind === 'launch' || form.kind === 'forceStop'" v-slot="{ id }" :label="t('package')">
        <input :id="id" v-model="form.package" class="mono" placeholder="com.example.app" />
      </UiField>
      <template v-else-if="form.kind === 'pull'">
        <UiField v-slot="{ id }" :label="t('remote')">
          <input :id="id" v-model="form.remote" class="mono" placeholder="/sdcard/Download/file.txt" />
        </UiField>
        <UiField v-slot="{ id }" :label="t('localDir')" :hint="t('localDirHint')">
          <span class="row">
            <input :id="id" v-model="form.localDir" class="mono" />
            <UiButton @click="chooseFolder">{{ t('choose') }}</UiButton>
          </span>
        </UiField>
      </template>
      <UiField v-else v-slot="{ id }" :label="t('command')" :hint="t('commandHint')">
        <textarea :id="id" v-model="form.command" class="mono" rows="4" spellcheck="false" placeholder="dumpsys battery" />
      </UiField>

      <UiField v-slot="{ id }" :label="t('concurrency')" :hint="t('concurrencyHint')">
        <input :id="id" v-model.number="form.concurrency" type="number" min="1" max="64" />
      </UiField>
      <label class="check"><input v-model="everyone" type="checkbox" /> {{ t('everyone') }}</label>
      <UiStatus :tone="targets.length ? 'lime' : 'muted'" :label="targets.length ? t('targets', { n: targets.length }) : t('noTargets')" />
      <UiButton :variant="confirming ? 'danger' : 'solid'" :disabled="!spec || !targets.length" @click="start">
        {{ confirming ? t('confirm', { n: targets.length }) : t('start', { n: targets.length }) }}
      </UiButton>
    </form>

    <section :aria-label="t('history')">
      <h2>{{ t('history') }}</h2>
      <p v-if="!batch.jobs.length" class="muted">{{ t('empty') }}</p>
      <JobCard v-for="j in batch.jobs" :key="j.id" :job="j" />
    </section>
  </div>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: 400px minmax(0, 1fr);
  height: 100%;
  min-height: 0;
}
form,
section {
  display: grid;
  align-content: start;
  gap: 14px;
  min-height: 0;
  overflow-y: auto;
  padding: 18px;
}
form {
  background: var(--panel);
  border-right: 1px solid var(--line);
}
h1 {
  font-size: 22px;
}
h2 {
  font-size: 16px;
}
.kinds {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.row {
  display: flex;
  gap: 8px;
}
.row input {
  flex: 1;
  width: 0 !important;
}
.check {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}
.check input {
  accent-color: var(--lime);
}
</style>
