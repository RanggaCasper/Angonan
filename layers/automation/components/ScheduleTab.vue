<script setup lang="ts">
import { isModuleEnabled, useT } from '#layers/core'
import { useDevicesStore, useDeviceSets } from '#layers/devices'
import { UiButton, UiField, UiStatus } from '#layers/ui'
import { computed, reactive, ref } from 'vue'
import type { Audience, Schedule, ScheduleSpec, Source } from '../generated/automation'
import { emptyTiming, fromTiming, toTiming } from '../src/timing'
import { useAutomationStore } from '../stores/automation'

const t = useT('automation')
const devices = useDevicesStore()
const automation = useAutomationStore()
const sets = useDeviceSets()
const groupsOn = isModuleEnabled('groups')

const open = ref(false)
const editing = ref<number | null>(null)
const removing = ref<number | null>(null)
const name = ref('')
const source = ref('')
const audience = ref('')
const loops = ref(1)
const kept = ref<string[]>([])
const timing = reactive(emptyTiming())
const DAYS = [1, 2, 3, 4, 5, 6, 0]
const MODES = ['daily', 'weekly', 'every', 'once', 'cron'] as const

const sourceKey = (s: Source): string => (s.kind === 'code' ? '' : `${s.kind}:${s.id}`)
const spec = computed<ScheduleSpec | null>(() => {
  const [kind, id] = source.value.split(':')
  const when = toTiming(timing)
  let who: Audience | null = null
  if (audience.value.startsWith('group:')) who = { kind: 'group', id: Number(audience.value.slice(6)) }
  else if (audience.value === 'devices' && kept.value.length) who = { kind: 'devices', ids: kept.value }
  if (!name.value.trim() || !when || !who || (kind !== 'macro' && kind !== 'script')) return null
  return { name: name.value, enabled: true, source: { kind, id: Number(id) }, audience: who, timing: when, loops: loops.value }
})

function edit(s: Schedule | null): void {
  open.value = true
  editing.value = s?.id ?? null
  name.value = s?.spec.name ?? ''
  source.value = s ? sourceKey(s.spec.source) : ''
  loops.value = s?.spec.loops ?? 1
  kept.value = s?.spec.audience.kind === 'devices' ? s.spec.audience.ids : devices.selectedOnline
  audience.value = !s ? '' : s.spec.audience.kind === 'group' ? `group:${s.spec.audience.id}` : 'devices'
  Object.assign(timing, s ? fromTiming(s.spec.timing) : emptyTiming())
}

async function save(): Promise<void> {
  if (spec.value && (await automation.saveSchedule(editing.value, spec.value))) open.value = false
}

function toggle(s: Schedule): void {
  void automation.saveSchedule(s.id, { ...s.spec, enabled: !s.spec.enabled })
}

function remove(id: number): void {
  if (removing.value !== id) removing.value = id
  else {
    removing.value = null
    void automation.removeSchedule(id)
  }
}

function toggleDay(d: number): void {
  timing.days = timing.days.includes(d) ? timing.days.filter((x) => x !== d) : [...timing.days, d]
}

function sourceName(s: Source): string {
  if (s.kind === 'macro') return automation.macros.find((m) => m.id === s.id)?.name ?? t('gone')
  if (s.kind === 'script') return automation.scripts.find((x) => x.id === s.id)?.name ?? t('gone')
  return ''
}

function audienceName(a: Audience): string {
  if (a.kind === 'devices') return t('deviceCount', { n: a.ids.length })
  return sets.value.find((g) => g.id === a.id)?.name ?? t('gone')
}

const when = (ms: number | null): string => (ms === null ? t('never') : new Date(ms).toLocaleString())
</script>

<template>
  <div class="tab">
    <p class="muted">{{ t('scheduleHint') }}</p>
    <div><UiButton variant="solid" @click="edit(null)">{{ t('newSchedule') }}</UiButton></div>

    <form v-if="open" @submit.prevent="save">
      <UiField v-slot="{ id }" :label="t('name')"><input :id="id" v-model="name" maxlength="80" /></UiField>
      <UiField v-slot="{ id }" :label="t('what')">
        <select :id="id" v-model="source">
          <option value="" disabled>{{ t('choose') }}</option>
          <optgroup :label="t('macros')">
            <option v-for="m in automation.macros" :key="m.id" :value="`macro:${m.id}`">{{ m.name }}</option>
          </optgroup>
          <optgroup :label="t('scripts')">
            <option v-for="s in automation.scripts" :key="s.id" :value="`script:${s.id}`">{{ s.name }}</option>
          </optgroup>
        </select>
      </UiField>
      <UiField v-slot="{ id }" :label="t('where')">
        <select :id="id" v-model="audience">
          <option value="" disabled>{{ t('choose') }}</option>
          <optgroup v-if="groupsOn" :label="t('groups')">
            <option v-for="g in sets" :key="g.id" :value="`group:${g.id}`">{{ g.name }}</option>
          </optgroup>
          <option v-if="kept.length" value="devices">{{ t('selectedDevices', { n: kept.length }) }}</option>
        </select>
      </UiField>
      <UiField v-slot="{ id }" :label="t('when')">
        <select :id="id" v-model="timing.mode">
          <option v-for="m in MODES" :key="m" :value="m">{{ t(`mode.${m}`) }}</option>
        </select>
      </UiField>
      <UiField v-if="timing.mode === 'once'" v-slot="{ id }" :label="t('date')"><input :id="id" v-model="timing.at" type="datetime-local" /></UiField>
      <UiField v-if="timing.mode === 'daily' || timing.mode === 'weekly'" v-slot="{ id }" :label="t('time')"><input :id="id" v-model="timing.time" type="time" /></UiField>
      <div v-if="timing.mode === 'weekly'" class="days" role="group" :aria-label="t('days')">
        <UiButton v-for="d in DAYS" :key="d" size="s" :variant="timing.days.includes(d) ? 'solid' : 'quiet'" :aria-pressed="timing.days.includes(d)" @click="toggleDay(d)">
          {{ t(`day.${d}`) }}
        </UiButton>
      </div>
      <UiField v-if="timing.mode === 'every'" v-slot="{ id }" :label="t('minutes')"><input :id="id" v-model.number="timing.minutes" type="number" min="1" max="59" /></UiField>
      <UiField v-if="timing.mode === 'cron'" v-slot="{ id }" :label="t('cron')" :hint="t('cronHint')"><input :id="id" v-model="timing.expression" class="mono" /></UiField>
      <UiField v-slot="{ id }" :label="t('loops')"><input :id="id" v-model.number="loops" type="number" min="1" max="10000" /></UiField>
      <div class="actions">
        <UiButton @click="open = false">{{ t('cancel') }}</UiButton>
        <UiButton variant="solid" :disabled="!spec" @click="save">{{ t('save') }}</UiButton>
      </div>
    </form>

    <p v-if="!automation.schedules.length" class="muted">{{ t('noSchedules') }}</p>
    <article v-for="s in automation.schedules" :key="s.id">
      <div class="title">
        <strong>{{ s.spec.name }}</strong>
        <span class="muted">{{ sourceName(s.spec.source) }} → {{ audienceName(s.spec.audience) }}</span>
      </div>
      <div class="times">
        <span>{{ t('next') }}: <span class="num">{{ when(s.nextAt) }}</span></span>
        <span v-if="s.lastResult" class="muted">{{ t(`result.${s.lastResult}`) }}, {{ when(s.lastAt) }}</span>
      </div>
      <UiStatus :tone="s.spec.enabled ? 'lime' : 'muted'" :label="s.spec.enabled ? t('enabled') : t('disabled')" />
      <UiButton size="s" @click="toggle(s)">{{ s.spec.enabled ? t('disable') : t('enable') }}</UiButton>
      <UiButton size="s" @click="edit(s)">{{ t('edit') }}</UiButton>
      <UiButton size="s" variant="danger" @click="remove(s.id)">{{ removing === s.id ? t('removeConfirm') : t('remove') }}</UiButton>
    </article>
  </div>
</template>

<style scoped>
.tab {
  display: grid;
  align-content: start;
  gap: 12px;
}
p {
  margin: 0;
}
form {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  align-items: end;
  gap: 12px;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--panel);
}
.days {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}
.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  grid-column: 1 / -1;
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
.title {
  flex: 1;
  display: grid;
  min-width: 180px;
}
.times {
  display: grid;
  font-size: 13px;
}
</style>
