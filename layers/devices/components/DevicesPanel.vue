<script setup lang="ts">
import { SlotOutlet, useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { computed, ref } from 'vue'
import type { Transport } from '../generated/devices'
import { TILE_SIZES, useDevicesStore } from '../stores/devices'
import WirelessDialog from './WirelessDialog.vue'

const t = useT('devices')
const store = useDevicesStore()
const wireless = ref(false)

const TRANSPORTS: (Transport | null)[] = [null, 'usb', 'tcp', 'emulator']
const counts = computed(() => {
  const n = new Map<Transport | null, number>([[null, store.all.length]])
  for (const d of store.all) n.set(d.transport, (n.get(d.transport) ?? 0) + 1)
  return n
})
</script>

<template>
  <div class="devices-panel">
    <section>
      <h2>{{ t('panel.functions') }}</h2>
      <div class="actions">
        <UiButton size="s" :disabled="!store.visible.length" @click="store.selectVisible()">{{ t('selectAll') }}</UiButton>
        <UiButton size="s" :disabled="!store.selection.length" @click="store.clearSelection()">
          {{ t('clear', { n: store.selection.length }) }}
        </UiButton>
        <UiButton size="s" @click="wireless = true">{{ t('wireless.open') }}</UiButton>
        <SlotOutlet name="devices.toolbar" />
      </div>
    </section>

    <section>
      <h2>{{ t('panel.view') }}</h2>
      <input v-model="store.search" type="search" :placeholder="t('search')" :aria-label="t('search')" />
      <div class="line">
        <span class="label">{{ t('tileSize') }}</span>
        <span class="sizes" role="group" :aria-label="t('tileSize')">
          <UiButton
            v-for="s in TILE_SIZES"
            :key="s"
            size="s"
            icon
            :variant="store.tileSize === s ? 'solid' : 'quiet'"
            :aria-pressed="store.tileSize === s"
            @click="store.tileSize = s"
          >
            {{ s.toUpperCase() }}
          </UiButton>
        </span>
      </div>
      <div class="tabs" role="group" :aria-label="t('panel.connection')">
        <button
          v-for="k in TRANSPORTS"
          :key="k ?? 'all'"
          type="button"
          :class="{ on: store.transport === k }"
          :aria-pressed="store.transport === k"
          @click="store.transport = k"
        >
          {{ k ? t(`transport.${k}`) : t('panel.all') }}
          <span class="num">{{ counts.get(k) ?? 0 }}</span>
        </button>
      </div>
    </section>

    <SlotOutlet name="devices.sidebar" />
    <WirelessDialog v-if="wireless" @close="wireless = false" />
  </div>
</template>

<style scoped>
.devices-panel {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
}
section {
  display: grid;
  gap: 10px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--line);
}
h2 {
  color: var(--text-2);
  font-family: var(--font-ui);
  font-size: 11.5px;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 6px;
}
.actions > :deep(.btn) {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
input[type='search'] {
  width: 100%;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
}
.line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.label {
  font-size: 13px;
}
.sizes {
  display: inline-flex;
  gap: 4px;
}
.tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
  border-bottom: 1px solid var(--line);
}
.tabs button {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 30px;
  padding: 0 8px;
  border: 0;
  border-bottom: 2px solid transparent;
  background: none;
  color: var(--text-2);
  font-size: 13px;
  cursor: pointer;
}
.tabs button:hover {
  color: var(--text);
}
.tabs .on {
  color: var(--text);
  border-color: var(--teal);
}
.tabs .num {
  font-size: 11px;
  color: var(--text-2);
}
</style>
