<script setup lang="ts">
import { useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiBadge, UiButton, UiStatus, type Tone } from '#layers/ui'
import { ref, watch } from 'vue'
import type { RunStatus } from '../generated/automation'
import { useAutomationStore } from '../stores/automation'

const props = defineProps<{ highlight: number | null }>()
const t = useT('automation')
const devices = useDevicesStore()
const automation = useAutomationStore()
const open = ref<number | null>(null)
const tones: Record<RunStatus, Tone> = { running: 'beacon', ok: 'lime', failed: 'danger', cancelled: 'muted' }

function show(id: number | null): void {
  open.value = id
  const run = automation.runs.find((r) => r.id === id)
  for (const d of run?.devices ?? []) void automation.loadLog(run!.id, d.device)
}
watch(
  () => props.highlight,
  (id) => {
    if (id !== null) show(id)
  },
  { immediate: true },
)
</script>

<template>
  <div class="tab">
    <p v-if="!automation.runs.length" class="muted">{{ t('noRuns') }}</p>
    <article v-for="r in automation.runs" :key="r.id">
      <header>
        <strong>{{ r.name }}</strong>
        <span class="muted num">{{ new Date(r.startedAt ?? 0).toLocaleTimeString() }}</span>
        <span class="spacer" />
        <UiBadge :tone="tones[r.status]" :solid="r.status === 'running'">{{ t(`status.${r.status}`) }}</UiBadge>
        <span class="num">{{ r.devices.filter((d) => d.status === 'ok').length }} / {{ r.devices.length }}</span>
        <UiButton v-if="r.status === 'running'" size="s" variant="danger" @click="automation.cancelRun(r.id)">{{ t('stop') }}</UiButton>
        <UiButton size="s" :aria-expanded="open === r.id" @click="show(open === r.id ? null : r.id)">{{ open === r.id ? t('hide') : t('show') }}</UiButton>
      </header>
      <ul v-if="open === r.id">
        <li v-for="d in r.devices" :key="d.device">
          <div>
            <span>{{ devices.nameOf(d.device) }}</span>
            <span class="num muted">{{ t('loopOf', { n: d.loopsDone, total: r.loops }) }}</span>
            <UiStatus :tone="tones[d.status]" :label="t(`status.${d.status}`)" />
          </div>
          <p v-if="d.error" class="error selectable">{{ d.error }}</p>
          <pre v-if="automation.logs.get(automation.logKey(r.id, d.device))?.length" class="mono selectable">{{ automation.logs.get(automation.logKey(r.id, d.device))!.join('\n') }}</pre>
        </li>
      </ul>
    </article>
  </div>
</template>

<style scoped>
.tab {
  display: grid;
  align-content: start;
  gap: 10px;
}
article {
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--panel);
}
header {
  display: flex;
  align-items: center;
  gap: 10px;
}
.spacer {
  flex: 1;
}
ul {
  display: grid;
  gap: 6px;
  max-height: 460px;
  margin: 10px 0 0;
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
  max-height: 200px;
  overflow: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 12px;
  color: var(--text-2);
}
</style>
