<script setup lang="ts">
import UiStatus from './UiStatus.vue'
import type { Tone } from '../composables/tone'

const props = defineProps<{
  name: string
  serial: string
  tone: Tone
  status: string
  selected: boolean
  /** How to select and open, shown on hover. */
  hint?: string
  detailLabel: string
  meta?: string
  openable?: boolean
}>()
export type PickMode = 'only' | 'toggle' | 'range' | 'addRange'
const emit = defineEmits<{ open: []; pick: [mode: PickMode]; details: [] }>()

/** As in a file manager: click picks one, Ctrl adds or removes, Shift picks a range. */
function pick(event: MouseEvent): void {
  // The second click of a double click only opens.
  if (event.detail > 1) return
  const add = event.ctrlKey || event.metaKey
  emit('pick', event.shiftKey ? (add ? 'addRange' : 'range') : add ? 'toggle' : 'only')
}

function open(): void {
  if (props.openable) emit('open')
}
</script>

<template>
  <article class="tile" :class="{ selected }" :aria-label="name" :title="hint" @click="pick" @dblclick="open">
    <header>
      <span class="check" aria-hidden="true" />
      <span class="name">{{ name }}</span>
      <button type="button" class="more" :aria-label="detailLabel" :title="detailLabel" @click.stop="emit('details')" @dblclick.stop>⋯</button>
    </header>
    <!-- Keys do not click: Enter opens, Space adds or removes, as Ctrl+click. -->
    <button
      type="button"
      class="screen"
      :class="{ openable }"
      :aria-label="name"
      :aria-pressed="selected"
      @keydown.enter.prevent="open"
      @keydown.space.prevent="emit('pick', 'toggle')"
    >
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
  cursor: pointer;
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
.check {
  flex: none;
  display: grid;
  place-items: center;
  width: 15px;
  height: 15px;
  border: 1.5px solid var(--text-2);
  border-radius: 4px;
}
.selected .check {
  border-color: var(--lime);
  background: var(--lime);
}
.selected .check::after {
  content: '';
  width: 4px;
  height: 8px;
  margin-top: -2px;
  border: solid var(--on-accent);
  border-width: 0 2px 2px 0;
  transform: rotate(45deg);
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
  cursor: inherit;
}
.screen:focus-visible {
  outline-offset: -2px;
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
