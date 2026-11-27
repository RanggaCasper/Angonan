<script setup lang="ts">
import { useT } from '#layers/core'
import { onBeforeUnmount, shallowRef, watch } from 'vue'
import { commands, type DeviceHealth } from '../generated/devices'

/** Live temperatures and battery current. Polls only while shown. */
const props = defineProps<{ id: string; online: boolean }>()
const t = useT('devices')
const health = shallowRef<DeviceHealth | null>(null)
const failed = shallowRef(false)
const INTERVAL = 2000
let timer: ReturnType<typeof setTimeout> | undefined
let generation = 0

async function poll(gen: number): Promise<void> {
  try {
    const next = await commands.health(props.id)
    if (gen !== generation) return
    health.value = next
    failed.value = false
  } catch {
    // A missed reading is not worth a toast; the next one may work.
    if (gen === generation) failed.value = true
  }
  if (gen === generation) timer = setTimeout(() => poll(gen), INTERVAL)
}

function stop(): void {
  generation++
  clearTimeout(timer)
}

watch(
  () => [props.id, props.online] as const,
  ([, online]) => {
    stop()
    health.value = null
    if (online) void poll(generation)
  },
  { immediate: true },
)
onBeforeUnmount(stop)

function temp(c: number | null | undefined): string {
  return c == null ? '—' : `${c.toFixed(1)} °C`
}

function tone(c: number | null | undefined): string | undefined {
  if (c == null) return undefined
  return c >= 55 ? 'hot' : c >= 45 ? 'warm' : undefined
}

function current(h: DeviceHealth | null): string {
  if (h?.currentMa == null) return '—'
  const sign = h.currentMa > 0 ? '+' : h.currentMa < 0 ? '−' : ''
  return `${sign}${Math.abs(h.currentMa)} mA`
}

function power(h: DeviceHealth | null): string | null {
  if (h?.currentMa == null || h.voltageMv == null) return null
  return `${((Math.abs(h.currentMa) * h.voltageMv) / 1e6).toFixed(2)} W`
}
</script>

<template>
  <dt>{{ t('health.batteryTemp') }}</dt>
  <dd class="num" :class="tone(health?.batteryTempC)">{{ temp(health?.batteryTempC) }}</dd>
  <dt>{{ t('health.cpuTemp') }}</dt>
  <dd class="num" :class="tone(health?.cpuTempC)">{{ temp(health?.cpuTempC) }}</dd>
  <dt>{{ t('health.gpuTemp') }}</dt>
  <dd class="num" :class="tone(health?.gpuTempC)">{{ temp(health?.gpuTempC) }}</dd>
  <dt>{{ t('health.current') }}</dt>
  <dd class="num">
    {{ current(health) }}
    <span v-if="health?.currentMa != null" class="muted">
      {{ health.currentMa > 0 ? t('health.in') : t('health.out') }}<template v-if="power(health)"> · {{ power(health) }}</template>
    </span>
    <span v-if="health?.charger" class="muted"> · {{ t(`health.charger.${health.charger}`) }}</span>
  </dd>
  <dt>{{ t('health.voltage') }}</dt>
  <dd class="num">{{ health?.voltageMv != null ? `${(health.voltageMv / 1000).toFixed(2)} V` : '—' }}</dd>
  <dd v-if="!online || failed" class="note muted">{{ online ? t('health.failed') : t('health.offline') }}</dd>
</template>

<style scoped>
.warm {
  color: var(--beacon);
}
.hot {
  color: var(--danger);
}
.note {
  grid-column: 1 / -1;
}
</style>
