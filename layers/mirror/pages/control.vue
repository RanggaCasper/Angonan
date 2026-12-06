<script setup lang="ts">
import { SlotOutlet, useT } from '#layers/core'
import { stateTone, useDevicesStore } from '#layers/devices'
import { UiStatus } from '#layers/ui'
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { useRoute } from 'vue-router'
import ControlScreen from '../components/ControlScreen.vue'
import ControlPanel from '../components/ControlPanel.vue'
import { commands, type StreamStats } from '../generated/stream'
import { useMirrorStore } from '../stores/mirror'

const t = useT('mirror')
const route = useRoute()
const id = computed(() => String(route.query.id ?? ''))
const devices = useDevicesStore()
const mirror = useMirrorStore()
const device = computed(() => devices.byId.get(id.value))
const online = computed(() => device.value?.state === 'online')
const control = computed(() => mirror.controls.get(id.value))

const showStats = ref(false)
const stats = shallowRef<StreamStats | null>(null)
let timer: ReturnType<typeof setInterval> | undefined
watch(showStats, (on) => {
  clearInterval(timer)
  stats.value = null
  if (!on) return
  timer = setInterval(() => {
    commands.stats().then(
      (all) => {
        stats.value = all.find((s) => s.id === id.value) ?? null
      },
      () => {},
    )
  }, 1000)
})
onBeforeUnmount(() => clearInterval(timer))
</script>

<template>
  <main class="control">
    <div class="view">
      <SlotOutlet :id="id" name="mirror.banner" />
      <div v-if="device && !online" class="bar" role="status">
        <UiStatus :tone="stateTone(device.state)" :label="t('notOnline')" />
      </div>
      <div v-else-if="control?.state === 'failed'" class="bar" role="status">
        <UiStatus tone="danger" :label="t('controlFailed')" :title="control.reason ?? ''" />
      </div>
      <div class="stage">
        <ControlScreen v-if="online" :id="id" :key="id" />
        <p v-else-if="devices.ready" class="muted gone">{{ device ? t('waiting') : t('gone') }}</p>
        <dl v-if="stats" class="stats mono">
          <dt>{{ t('stat.size') }}</dt>
          <dd>{{ stats.size ? `${stats.size.width}×${stats.size.height}` : '–' }}</dd>
          <dt>FPS</dt>
          <dd>{{ (stats.fps ?? 0).toFixed(1) }}</dd>
          <dt>kbps</dt>
          <dd>{{ Math.round(stats.kbps ?? 0) }}</dd>
          <dt>{{ t('stat.dropped') }}</dt>
          <dd>{{ stats.dropped }}</dd>
        </dl>
      </div>
    </div>
    <ControlPanel :id="id" v-model:stats="showStats" :disabled="!online" />
  </main>
</template>

<style scoped>
.control {
  display: flex;
  height: 100%;
}
.view {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
}
.bar {
  padding: 6px 12px;
  background: var(--panel);
  border-bottom: 1px solid var(--line);
}
.stage {
  position: relative;
  flex: 1;
  min-height: 0;
}
.gone {
  display: grid;
  place-items: center;
  height: 100%;
  margin: 0;
}
.stats {
  position: absolute;
  left: 8px;
  top: 8px;
  display: grid;
  grid-template-columns: auto auto;
  gap: 2px 10px;
  margin: 0;
  padding: 6px 9px;
  border-radius: 6px;
  background: rgb(6 12 10 / 78%);
  font-size: 11px;
  pointer-events: none;
}
dd {
  margin: 0;
  text-align: right;
}
</style>
