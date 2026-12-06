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
  /** Display-only rotation of the media, in degrees. */
  rotation?: number
  /** Shows a rotate button when given. */
  rotateLabel?: string
}>()
export type PickMode = 'only' | 'toggle' | 'range' | 'addRange'
const emit = defineEmits<{ open: []; pick: [mode: PickMode]; details: []; rotate: [] }>()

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
      <button
        v-if="rotateLabel"
        type="button"
        class="more"
        :aria-label="rotateLabel"
        :title="rotateLabel"
        @click.stop="emit('rotate')"
        @dblclick.stop
      >
        ⟳
      </button>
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
      <span class="media" :class="{ quarter: rotation === 90 || rotation === 270 }" :style="rotation ? { '--turn': `${rotation}deg` } : undefined">
        <slot name="media" />
      </span>
      <span class="badges"><slot name="badges" /></span>
    </button>
    <footer>
      <UiStatus :tone="tone" :label="status" />
      <span v-if="meta" class="meta num">{{ meta }}</span>
      <span class="serial mono" :title="serial">{{ serial }}</span>
      <span v-if="$slots.chips" class="chips"><slot name="chips" /></span>
    </footer>
  </article>
</template>

<style scoped>
.tile {
  container: tile / inline-size;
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
  container-type: size;
  overflow: hidden;
}
.media {
  position: absolute;
  left: 50%;
  top: 50%;
  width: 100cqw;
  height: 100cqh;
  transform: translate(-50%, -50%) rotate(var(--turn, 0deg));
}
/* A quarter turn swaps the sides, so the turned box still fills the screen. */
.media.quarter {
  width: 100cqh;
  height: 100cqw;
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
  white-space: nowrap;
}
.chips {
  grid-column: 1 / -1;
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
  min-width: 0;
  margin-top: 3px;
}
.chips:empty {
  display: none;
}
.serial {
  grid-column: 1 / -1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-2);
  font-size: 10.5px;
}
/* Small tiles: smaller text, and status and meta on their own lines so nothing wraps. */
@container tile (max-width: 170px) {
  header {
    gap: 5px;
    padding-left: 7px;
  }
  .name {
    font-size: 12px;
  }
  .more {
    width: 20px;
  }
  footer {
    grid-template-columns: 1fr;
    padding: 4px 7px 5px;
  }
  footer :deep(.status) {
    font-size: 10.5px;
  }
  .meta {
    font-size: 10px;
  }
  .serial {
    font-size: 9px;
  }
}
</style>
