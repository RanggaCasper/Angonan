<script setup lang="ts">
import { SlotOutlet, contributionsOf, useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import DeviceDetails from '../components/DeviceDetails.vue'
import DeviceGrid from '../components/DeviceGrid.vue'
import WirelessDialog from '../components/WirelessDialog.vue'
import type { TileSize } from '../src/layout'
import { useDevicesStore } from '../stores/devices'

const t = useT('devices')
const store = useDevicesStore()
const sidebar = contributionsOf('devices.sidebar')
const detailsOf = ref<string | null>(null)
const wireless = ref(false)

const SIZES: TileSize[] = ['s', 'm', 'l']
const stored = localStorage.getItem('devices.tileSize')
const size = ref<TileSize>(SIZES.find((s) => s === stored) ?? 'm')
watch(size, (s) => localStorage.setItem('devices.tileSize', s))

function keys(event: KeyboardEvent): void {
  const el = event.target as HTMLElement
  if (el.closest('input:not([type=checkbox]), textarea, select, dialog')) return
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a') {
    event.preventDefault()
    store.selectVisible()
  } else if (event.key === 'Escape') {
    store.clearSelection()
  }
}
onMounted(() => window.addEventListener('keydown', keys))
onBeforeUnmount(() => window.removeEventListener('keydown', keys))
</script>

<template>
  <div class="page" :class="{ wide: !sidebar.length }">
    <aside v-if="sidebar.length"><SlotOutlet name="devices.sidebar" /></aside>
    <section>
      <div class="toolbar">
        <input v-model="store.search" type="search" :placeholder="t('search')" :aria-label="t('search')" />
        <UiButton size="s" :disabled="!store.visible.length" @click="store.selectVisible()">{{ t('selectAll') }}</UiButton>
        <UiButton v-if="store.selection.length" size="s" @click="store.clearSelection()">
          {{ t('clear', { n: store.selection.length }) }}
        </UiButton>
        <span class="spacer" />
        <UiButton size="s" @click="wireless = true">{{ t('wireless.open') }}</UiButton>
        <SlotOutlet name="devices.toolbar" />
        <span class="sizes" role="group" :aria-label="t('tileSize')">
          <UiButton v-for="s in SIZES" :key="s" size="s" icon :variant="size === s ? 'solid' : 'quiet'" :aria-pressed="size === s" @click="size = s">
            {{ s.toUpperCase() }}
          </UiButton>
        </span>
      </div>
      <SlotOutlet name="devices.banner" />
      <DeviceGrid v-if="store.visible.length" class="fill" :devices="store.visible" :size="size" @details="detailsOf = $event" />
      <div v-else class="empty fill">
        <div v-if="store.adb && !store.adb.running">
          <h2>{{ t('empty.adbTitle') }}</h2>
          <p class="muted">{{ t('empty.adbText') }}</p>
          <p v-if="store.adb.detail" class="mono muted selectable">{{ store.adb.detail }}</p>
          <UiButton variant="solid" @click="store.restartAdb()">{{ t('adb.restart') }}</UiButton>
        </div>
        <div v-else-if="store.all.length">
          <h2>{{ t('empty.filteredTitle') }}</h2>
          <p class="muted">{{ t('empty.filteredText') }}</p>
        </div>
        <div v-else-if="store.ready">
          <h2>{{ t('empty.title') }}</h2>
          <ol class="muted">
            <li>{{ t('empty.step1') }}</li>
            <li>{{ t('empty.step2') }}</li>
            <li>{{ t('empty.step3') }}</li>
          </ol>
        </div>
      </div>
    </section>
    <WirelessDialog v-if="wireless" @close="wireless = false" />
    <DeviceDetails v-if="detailsOf" :id="detailsOf" :key="detailsOf" @close="detailsOf = null" />
  </div>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: 232px minmax(0, 1fr);
  height: 100%;
  min-height: 0;
}
.wide {
  grid-template-columns: minmax(0, 1fr);
}
aside {
  min-height: 0;
  overflow-y: auto;
  border-right: 1px solid var(--line);
  background: var(--panel);
}
section {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}
.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  padding: 9px 12px;
  border-bottom: 1px solid var(--line);
}
input[type='search'] {
  width: 250px;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--panel);
}
.spacer {
  flex: 1;
}
.sizes {
  display: inline-flex;
  gap: 4px;
}
.fill {
  flex: 1;
  min-height: 0;
}
.empty {
  display: grid;
  place-items: center;
  background: var(--console);
  padding: 24px;
}
.empty > div {
  max-width: 480px;
}
ol {
  display: grid;
  gap: 8px;
  padding-left: 20px;
}
</style>
