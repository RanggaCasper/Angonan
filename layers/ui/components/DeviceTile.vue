<script setup lang="ts">
import UiStatus from './UiStatus.vue'
import type { Tone } from '../composables/tone'

defineProps<{
  name: string
  serial: string
  tone: Tone
  status: string
  selected: boolean
  selectLabel: string
  detailLabel: string
  meta?: string
  openable?: boolean
}>()
const emit = defineEmits<{ open: []; toggle: [event: MouseEvent]; details: [] }>()

function activate(event: MouseEvent): void {
  if (event.ctrlKey || event.metaKey || event.shiftKey) emit('toggle', event)
  else emit('open')
}
</script>

<template>
  <article class="tile" :class="{ selected }" :aria-label="name">
    <header>
      <input
        type="checkbox"
        :checked="selected"
        :aria-label="selectLabel"
        @click.prevent.stop="emit('toggle', $event)"
        @keydown.space.prevent="emit('toggle', new MouseEvent('click'))"
      />
      <span class="name" :title="name">{{ name }}</span>
      <button type="button" class="more" :aria-label="detailLabel" :title="detailLabel" @click.stop="emit('details')">⋯</button>
    </header>
    <button type="button" class="screen" :class="{ openable }" :aria-label="name" @click="activate">
      <slot name="media" />
      <span class="badges"><slot name="badges" /></span>
    </button>
    <footer>
      <UiStatus :tone="tone" :label="status" />
      <span v-if="meta" class="meta num">{{ meta }}</span>
      <span class="serial mono" :title="serial">{{ serial }}</span>
    </footer>
  </article>
</template>

<style scoped>
.tile {
  display: flex;
  flex-direction: column;
  min-width: 0;
  height: 100%;
  border-radius: var(--radius);
  background: var(--panel);
  overflow: hidden;
}
.selected {
  outline: 2px solid var(--lime);
  outline-offset: 0;
}
header {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 32px;
  padding: 0 4px 0 9px;
}
input {
  flex: none;
  width: 15px;
  height: 15px;
  margin: 0;
  accent-color: var(--lime);
  cursor: pointer;
}
.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 13px;
  font-weight: 500;
}
.more {
  flex: none;
  width: 26px;
  height: 24px;
  border: 0;
  border-radius: 6px;
  background: none;
  color: var(--text-2);
  cursor: pointer;
}
.more:hover {
  background: var(--panel-2);
  color: var(--text);
}
.screen {
  position: relative;
  flex: 1;
  min-height: 0;
  display: block;
  width: 100%;
  padding: 0;
  border: 0;
  background: #060c0a;
  cursor: default;
}
.screen:focus-visible {
  outline-offset: -2px;
}
.screen.openable {
  cursor: pointer;
}
.badges {
  position: absolute;
  left: 6px;
  right: 6px;
  top: 6px;
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  pointer-events: none;
}
footer {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: center;
  gap: 0 6px;
  padding: 5px 9px 6px;
}
.meta {
  font-size: 12px;
  color: var(--text-2);
}
.serial {
  grid-column: 1 / -1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-2);
  font-size: 10.5px;
}
</style>
