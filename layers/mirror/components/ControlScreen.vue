<script setup lang="ts">
import { isModuleEnabled, RealtimeSocket, reportError, useT } from '#layers/core'
import { computed, onBeforeUnmount, onMounted, reactive, ref, useTemplateRef } from 'vue'
import { commands, type InputClientMsg, type TouchPhase } from '../generated/control'
import { contain, keycodeOf, metaOf, needsClipboard, pointIn, shortcutOf, wheelSteps } from '../src/input'
import VideoCanvas from './VideoCanvas.vue'

const props = defineProps<{ id: string }>()
const emit = defineEmits<{ size: [width: number, height: number] }>()
const t = useT('mirror')
const canControl = isModuleEnabled('control')

const area = useTemplateRef<HTMLElement>('area')
const keyboard = useTemplateRef<HTMLTextAreaElement>('keyboard')
const box = reactive({ width: 0, height: 0 })
const video = reactive({ width: 0, height: 0 })
const fitted = computed(() => contain(box, video))
const focused = ref(false)
const pressed = new Set<number>()

const socket = new RealtimeSocket<InputClientMsg>('input', {
  // Opening early means the first gesture is not delayed by the session start.
  onOpen: () => socket.send({ t: 'open', id: props.id }),
})

const observer = new ResizeObserver(([entry]) => {
  if (entry) Object.assign(box, { width: entry.contentRect.width, height: entry.contentRect.height })
})
onMounted(() => {
  if (area.value) observer.observe(area.value)
  if (canControl) socket.connect()
  keyboard.value?.focus()
})
onBeforeUnmount(() => {
  observer.disconnect()
  socket.close()
})

function onSize(width: number, height: number): void {
  Object.assign(video, { width, height })
  emit('size', width, height)
}

function touch(event: PointerEvent, phase: TouchPhase): void {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  socket.send({ t: 'touch', id: props.id, phase, pointer: event.pointerId & 0xff, p: pointIn(rect, event.clientX, event.clientY) })
}

function down(event: PointerEvent): void {
  if (!canControl) return
  keyboard.value?.focus()
  if (event.pointerType === 'mouse' && event.button !== 0) {
    // Same habit as scrcpy: right is Back, middle is Home.
    if (event.button === 2) void commands.keyAction(props.id, 'back').catch(reportError)
    if (event.button === 1) void commands.keyAction(props.id, 'home').catch(reportError)
    event.preventDefault()
    return
  }
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  pressed.add(event.pointerId)
  touch(event, 'down')
  event.preventDefault()
}

function move(event: PointerEvent): void {
  if (pressed.has(event.pointerId)) touch(event, 'move')
}

function up(event: PointerEvent, phase: 'up' | 'cancel'): void {
  if (pressed.delete(event.pointerId)) touch(event, phase)
}

function wheel(event: WheelEvent): void {
  if (!canControl) return
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  socket.send({ t: 'scroll', id: props.id, p: pointIn(rect, event.clientX, event.clientY), ...wheelSteps(event) })
}

function key(event: KeyboardEvent, phase: 'down' | 'up'): void {
  // The input method owns the keyboard while composing.
  if (event.isComposing) return
  const keycode = keycodeOf(event.code) ?? shortcutOf(event)
  if (keycode === null) return
  event.preventDefault()
  socket.send({ t: 'key', id: props.id, phase, keycode, meta: metaOf(event) })
}

function paste(text: string): void {
  if (text) commands.typeText(props.id, text).then((r) => r.forEach((x) => x.error && reportError(x.error)), reportError)
}

/** Takes what was typed out of the hidden field. */
function typed(): void {
  const el = keyboard.value
  if (!el?.value) return
  const text = el.value
  el.value = ''
  if (needsClipboard(text)) paste(text)
  else socket.send({ t: 'text', id: props.id, text })
}

function onInput(event: Event): void {
  if (!(event as InputEvent).isComposing) typed()
}

function onPaste(event: ClipboardEvent): void {
  event.preventDefault()
  paste(event.clipboardData?.getData('text/plain') ?? '')
}
</script>

<template>
  <div ref="area" class="area" :class="{ focused }">
    <div
      class="screen"
      :style="{ width: `${fitted.width}px`, height: `${fitted.height}px` }"
      @pointerdown="down"
      @pointermove="move"
      @pointerup="up($event, 'up')"
      @pointercancel="up($event, 'cancel')"
      @wheel.prevent="wheel"
      @contextmenu.prevent
    >
      <VideoCanvas :id="id" profile="full" @size="onSize" />
    </div>
    <textarea
      v-if="canControl"
      ref="keyboard"
      class="keyboard"
      rows="1"
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      :aria-label="t('keyboard')"
      @focus="focused = true"
      @blur="focused = false"
      @keydown="key($event, 'down')"
      @keyup="key($event, 'up')"
      @input="onInput"
      @compositionend="typed"
      @paste="onPaste"
    />
  </div>
</template>

<style scoped>
.area {
  position: relative;
  display: grid;
  place-items: center;
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  background: #060c0a;
}
.screen {
  touch-action: none;
  cursor: crosshair;
}
.keyboard {
  position: absolute;
  left: 0;
  bottom: 0;
  width: 1px;
  height: 1px;
  padding: 0;
  border: 0;
  opacity: 0;
  resize: none;
  user-select: text;
}
</style>
