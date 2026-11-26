<script setup lang="ts">
import { errorText, useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiBadge, UiButton, UiStatus, type Tone } from '#layers/ui'
import { computed, ref } from 'vue'
import type { Job, Task } from '../generated/batch'
import { detailOf } from '../src/form'
import { countTasks, useBatchStore } from '../stores/batch'

const props = defineProps<{ job: Job }>()
const t = useT('batch')
const devices = useDevicesStore()
const batch = useBatchStore()
const open = ref(false)
const counts = computed(() => countTasks(props.job.tasks))
const detail = computed(() => (props.job.spec.kind === 'wallpaper' ? t(`wallpaper.screen.${props.job.spec.screens}`) : detailOf(props.job.spec)))
/** Failures first: they are what the operator has to look at. */
const tasks = computed(() => {
  const rank: Record<Task['status'], number> = { failed: 0, running: 1, queued: 2, cancelled: 3, ok: 4 }
  return [...props.job.tasks].sort((a, b) => rank[a.status] - rank[b.status])
})
const tones: Record<Task['status'], Tone> = { ok: 'lime', failed: 'danger', running: 'beacon', queued: 'muted', cancelled: 'muted' }

function label(task: Task): string {
  const status = t(`status.${task.status}`)
  return task.status === 'running' && task.progress !== null ? `${status} ${task.progress}%` : status
}

/** Technical reason after the translated sentence. */
function reason(task: Task): string {
  if (!task.error) return ''
  return 'detail' in task.error ? `${errorText(task.error)} ${task.error.detail}` : errorText(task.error)
}
</script>

<template>
  <article>
    <header>
      <div class="what">
        <strong>{{ t(`kind.${job.spec.kind}`) }}</strong>
        <span class="mono muted" :title="detail">{{ detail }}</span>
      </div>
      <UiBadge v-if="counts.failed" tone="danger">{{ t('failed', { n: counts.failed }) }}</UiBadge>
      <UiBadge :tone="job.state === 'running' ? 'beacon' : 'lime'">{{ t('ok', { n: counts.ok, total: counts.total }) }}</UiBadge>
      <UiButton v-if="job.state === 'running'" size="s" variant="danger" @click="batch.cancel(job.id)">{{ t('cancel') }}</UiButton>
      <UiButton size="s" :aria-expanded="open" @click="open = !open">{{ open ? t('hide') : t('show') }}</UiButton>
    </header>
    <progress :value="counts.done" :max="counts.total" :aria-label="t('progress')" />
    <ul v-if="open">
      <li v-for="task in tasks" :key="task.device">
        <div>
          <span>{{ devices.nameOf(task.device) }}</span>
          <UiStatus :tone="tones[task.status]" :label="label(task)" />
        </div>
        <p v-if="task.error" class="error">{{ reason(task) }}</p>
        <pre v-if="task.output.trim()" class="mono selectable">{{ task.output.trim() }}</pre>
      </li>
    </ul>
  </article>
</template>

<style scoped>
article {
  display: grid;
  gap: 8px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--panel);
}
header {
  display: flex;
  align-items: center;
  gap: 8px;
}
.what {
  flex: 1;
  display: grid;
  min-width: 0;
}
.what span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
}
progress {
  width: 100%;
  height: 6px;
  accent-color: var(--teal);
}
ul {
  display: grid;
  gap: 6px;
  max-height: 420px;
  margin: 0;
  padding: 0;
  overflow: auto;
  list-style: none;
}
li {
  padding: 7px 10px;
  border-radius: 6px;
  background: var(--surface);
}
li > div {
  display: flex;
  justify-content: space-between;
  gap: 10px;
}
.error {
  margin: 4px 0 0;
  color: var(--danger);
  font-size: 12px;
  overflow-wrap: anywhere;
}
pre {
  margin: 6px 0 0;
  max-height: 180px;
  overflow: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 12px;
  color: var(--text-2);
}
</style>
