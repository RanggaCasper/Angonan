<script setup lang="ts">
import { emit, errorText, pickFile, useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { computed, ref, watch } from 'vue'
import type { JobSpec } from '../generated/batch'
import { APP_FILES } from '../src/form'
import { useBatchStore } from '../stores/batch'

const props = defineProps<{ id: string }>()
const t = useT('batch')
const batch = useBatchStore()
/** The job started here, reported once it ends. */
const jobId = ref<number | null>(null)
const job = computed(() => batch.jobs.find((j) => j.id === jobId.value))
const REMOTE_DIR = '/sdcard/Download'

const task = computed(() => job.value?.tasks.find((x) => x.device === props.id))

watch(
  () => task.value?.status,
  (status) => {
    if (!status || status === 'queued' || status === 'running') return
    jobId.value = null
    if (status === 'ok') emit('core:notice', { kind: 'success', message: t('control.done') })
    else if (status === 'failed') emit('core:error', { message: t('control.failed'), detail: task.value?.error ? errorText(task.value.error) : undefined })
  },
)

async function run(spec: JobSpec): Promise<void> {
  const created = await batch.run(spec, [props.id], 1)
  if (!created) return
  jobId.value = created.id
  emit('core:notice', { message: t('control.started') })
}

async function install(): Promise<void> {
  const path = await pickFile(t('chooseFile'), APP_FILES)
  if (path) await run({ kind: 'installApk', path, grant: false })
}

async function push(): Promise<void> {
  const local = await pickFile(t('chooseFile'))
  if (local) await run({ kind: 'push', local, remoteDir: REMOTE_DIR })
}
</script>

<template>
  <UiButton :disabled="job?.state === 'running'" @click="install">
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4v11M7 10l5 5 5-5M5 20h14" /></svg>
    {{ t('control.install') }}
  </UiButton>
  <UiButton :disabled="job?.state === 'running'" :title="t('control.pushHint', { dir: REMOTE_DIR })" @click="push">
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 3H6v18h12V7zM14 3v4h4M12 17v-6M9 14l3-3 3 3" /></svg>
    {{ t('control.push') }}
  </UiButton>
</template>

<style scoped>
svg {
  flex: none;
  width: 18px;
  height: 18px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
