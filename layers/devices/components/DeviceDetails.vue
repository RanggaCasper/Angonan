<script setup lang="ts">
import { SlotOutlet, useT } from '#layers/core'
import { UiButton, UiDialog, UiStatus } from '#layers/ui'
import { computed } from 'vue'
import { stateTone } from '../src/state'
import DeviceHealth from './DeviceHealth.vue'
import { useDevicesStore } from '../stores/devices'

const props = defineProps<{ id: string }>()
const emit = defineEmits<{ close: [] }>()
const t = useT('devices')
const store = useDevicesStore()
const device = computed(() => store.byId.get(props.id))
</script>

<template>
  <UiDialog :title="store.nameOf(id)" :close-label="t('close')" @close="emit('close')">
    <dl v-if="device">
      <dt>{{ t('details.status') }}</dt>
      <dd><UiStatus :tone="stateTone(device.state)" :label="t(`state.${device.state}`)" /></dd>
      <dt>{{ t('details.serial') }}</dt>
      <dd class="mono selectable">{{ device.id }}</dd>
      <dt>{{ t('details.model') }}</dt>
      <dd>{{ [device.manufacturer, device.model].filter(Boolean).join(' ') || t('unknown') }}</dd>
      <dt>{{ t('details.android') }}</dt>
      <dd>{{ device.androidVersion ?? t('unknown') }} <span v-if="device.apiLevel" class="muted">(API {{ device.apiLevel }})</span></dd>
      <dt>{{ t('details.battery') }}</dt>
      <dd class="num">{{ device.battery ? `${device.battery.level}%` : t('unknown') }} <span v-if="device.battery?.charging" class="muted">{{ t('details.charging') }}</span></dd>
      <dt>{{ t('details.sim') }}</dt>
      <dd class="sims">
        <span v-for="(sim, i) in device.sims" :key="i" class="sim">{{ sim }}</span>
        <span v-if="!device.sims.length" class="muted">{{ t('details.noSim') }}</span>
      </dd>
      <dt>{{ t('details.transport') }}</dt>
      <dd>{{ t(`transport.${device.transport}`) }}</dd>
      <DeviceHealth :id="id" :online="device.state === 'online'" />
    </dl>
    <p v-else class="muted">{{ t('details.gone') }}</p>
    <SlotOutlet :id="id" name="devices.details" />
    <template #actions>
      <UiButton :disabled="!device" @click="store.refresh(id)">{{ t('details.refresh') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
dl {
  display: grid;
  grid-template-columns: 110px 1fr;
  gap: 7px 12px;
  margin: 0;
}
dt {
  color: var(--text-2);
}
dd {
  margin: 0;
}
.sims {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}
.sim {
  padding: 0 8px;
  border: 1px solid color-mix(in srgb, var(--teal) 55%, transparent);
  border-radius: 999px;
  background: color-mix(in srgb, var(--teal) 16%, transparent);
  font-size: 12px;
  line-height: 20px;
}
</style>
