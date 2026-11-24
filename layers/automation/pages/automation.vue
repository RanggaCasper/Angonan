<script setup lang="ts">
import { useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { ref } from 'vue'
import MacroTab from '../components/MacroTab.vue'
import RunsTab from '../components/RunsTab.vue'
import ScheduleTab from '../components/ScheduleTab.vue'
import ScriptTab from '../components/ScriptTab.vue'

const t = useT('automation')
const TABS = ['macros', 'scripts', 'schedules', 'runs'] as const
const tab = ref<(typeof TABS)[number]>('macros')
const highlight = ref<number | null>(null)

function started(runId: number): void {
  highlight.value = runId
  tab.value = 'runs'
}
</script>

<template>
  <div class="page">
    <nav :aria-label="t('title')">
      <UiButton v-for="x in TABS" :key="x" :variant="tab === x ? 'solid' : 'quiet'" :aria-pressed="tab === x" @click="tab = x">{{ t(x) }}</UiButton>
    </nav>
    <div class="content">
      <MacroTab v-if="tab === 'macros'" @started="started" />
      <!-- Kept alive: unsaved code must survive a look at another tab. -->
      <KeepAlive><ScriptTab v-if="tab === 'scripts'" @started="started" /></KeepAlive>
      <ScheduleTab v-if="tab === 'schedules'" />
      <RunsTab v-if="tab === 'runs'" :highlight="highlight" />
    </div>
  </div>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  gap: 14px;
  height: 100%;
  padding: 16px;
}
nav {
  display: flex;
  gap: 6px;
}
.content {
  min-height: 0;
  overflow-y: auto;
}
</style>
