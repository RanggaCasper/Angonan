<script setup lang="ts">
import { emit, SlotOutlet, contributionsOf, useT } from '#layers/core'
import { DeviceTile, UiBadge } from '#layers/ui'
import { useVirtualizer } from '@tanstack/vue-virtual'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import type { Device } from '../generated/devices'
import { writeDraggedDevices } from '../src/drag'
import { gridLayout, type TileSize } from '../src/layout'
import { stateTone } from '../src/state'
import { useDevicesStore } from '../stores/devices'

const props = defineProps<{ devices: Device[]; size: TileSize }>()
const details = defineEmits<{ details: [id: string] }>()

const t = useT('devices')
const store = useDevicesStore()
const media = contributionsOf('devices.tile.media')
const scroller = useTemplateRef<HTMLElement>('scroller')
const width = ref(0)
const layout = computed(() => gridLayout(width.value, props.devices.length, props.size))

const virtualizer = useVirtualizer(
  computed(() => ({
    count: layout.value.rows,
    getScrollElement: () => scroller.value,
    estimateSize: () => layout.value.rowHeight,
    // Rows outside the view are not rendered, so their streams stop.
    overscan: 0,
  })),
)
watch(
  () => layout.value.rowHeight,
  () => void nextTick(() => virtualizer.value.measure()),
)

let observer: ResizeObserver | undefined
onMounted(() => {
  observer = new ResizeObserver(([entry]) => {
    width.value = entry?.contentRect.width ?? 0
  })
  if (scroller.value) observer.observe(scroller.value)
})
onBeforeUnmount(() => observer?.disconnect())

function rowOf(index: number): Device[] {
  const start = index * layout.value.columns
  return props.devices.slice(start, start + layout.value.columns)
}

function open(device: Device): void {
  store.keepSelectionOnOpen(device.id)
  if (device.state === 'online') emit('devices:open', { id: device.id, name: store.nameOf(device.id) })
}

function drag(event: DragEvent, id: string): void {
  writeDraggedDevices(event, store.selected.has(id) ? store.selection : [id])
}

function metaOf(device: Device): string {
  const parts = []
  if (device.androidVersion) parts.push(`A${device.androidVersion}`)
  if (device.battery) parts.push(`${device.battery.charging ? '⚡' : ''}${device.battery.level}%`)
  if (device.battery?.temperature != null) parts.push(`${Math.round(device.battery.temperature / 10)}°C`)
  return parts.join(' · ')
}
</script>

<template>
  <div ref="scroller" class="grid" role="list" :aria-label="t('grid')">
    <div :style="{ height: `${virtualizer.getTotalSize()}px`, position: 'relative' }">
      <div
        v-for="row in virtualizer.getVirtualItems()"
        :key="row.index"
        class="row"
        :style="{ transform: `translateY(${row.start}px)`, height: `${layout.tileHeight}px`, gridTemplateColumns: `repeat(${layout.columns}, minmax(0, 1fr))` }"
      >
        <div v-for="device in rowOf(row.index)" :key="device.id" role="listitem" draggable="true" @dragstart="drag($event, device.id)">
          <DeviceTile
            :name="store.nameOf(device.id)"
            :serial="device.id"
            :tone="stateTone(device.state)"
            :status="t(`state.${device.state}`)"
            :meta="metaOf(device)"
            :selected="store.selected.has(device.id)"
            :hint="t('pickHint')"
            :detail-label="t('details.open', { name: store.nameOf(device.id) })"
            :openable="device.state === 'online' && media.length > 0"
            :rotation="store.rotation[device.id] ?? 0"
            :rotate-label="device.state === 'online' && media.length > 0 ? t('rotate') : undefined"
            @open="open(device)"
            @pick="store.pick(device.id, $event)"
            @details="details('details', device.id)"
            @rotate="store.rotate(device.id)"
          >
            <template #media>
              <SlotOutlet v-if="device.state === 'online'" :id="device.id" name="devices.tile.media" :device="device" />
              <span v-else class="hint">{{ t(`help.${device.state}`) }}</span>
            </template>
            <template #chips>
              <span v-for="(sim, i) in device.sims" :key="i" class="sim" :title="t('details.sim')">{{ sim }}</span>
            </template>
            <template #badges>
              <UiBadge :tone="device.transport === 'usb' ? 'teal' : 'beacon'" solid>{{ t(`badge.${device.transport}`) }}</UiBadge>
              <SlotOutlet :id="device.id" name="devices.tile.badge" />
            </template>
          </DeviceTile>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.grid {
  height: 100%;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 10px;
  background: var(--console);
  scrollbar-gutter: stable;
}
.row {
  position: absolute;
  inset: 0 0 auto;
  display: grid;
  gap: var(--gap);
}
.row > div {
  min-width: 0;
  height: 100%;
}
.sim {
  display: inline-block;
  max-width: 100%;
  padding: 0 7px;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--teal) 55%, transparent);
  border-radius: 999px;
  background: color-mix(in srgb, var(--teal) 16%, transparent);
  color: var(--text);
  font-size: 10.5px;
  font-weight: 500;
  line-height: 17px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.hint {
  display: grid;
  place-items: center;
  height: 100%;
  padding: 12px;
  color: var(--text-2);
  font-size: 12px;
  text-align: center;
}
</style>
