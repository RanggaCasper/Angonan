<script setup lang="ts">
import { useT } from '#layers/core'
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import type { ProfileKind } from '../generated/stream'
import { usePool } from '../composables/pool'
import { useMirrorStore } from '../stores/mirror'

const props = defineProps<{ id: string; profile: ProfileKind }>()
const emit = defineEmits<{ size: [width: number, height: number] }>()

const t = useT('mirror')
const mirror = useMirrorStore()
const host = useTemplateRef<HTMLElement>('host')
const shown = ref(false)
const hidden = ref(document.visibilityState === 'hidden')
const state = computed(() => mirror.streams.get(props.id))
let detach: (() => void) | null = null

function stop(): void {
  detach?.()
  detach = null
}

function start(): void {
  const pool = usePool()
  if (detach || !pool || !host.value || hidden.value) return
  // A canvas can be handed to a worker only once, so every start gets a new one.
  const canvas = document.createElement('canvas')
  const previous = host.value.querySelector('canvas')
  const offscreen = canvas.transferControlToOffscreen()
  detach = pool.attach(props.id, props.profile, offscreen, {
    onSize: (w, h) => emit('size', w, h),
    onFrame: () => {
      // Until then the last picture of the old canvas stays visible.
      for (const old of host.value?.querySelectorAll('canvas') ?? []) if (old !== canvas) old.remove()
      canvas.style.visibility = 'visible'
      shown.value = true
    },
  })
  canvas.style.visibility = previous ? 'hidden' : 'visible'
  host.value.append(canvas)
}

function visibility(): void {
  hidden.value = document.visibilityState === 'hidden'
  if (hidden.value) stop()
  else start()
}

watch(
  () => [props.id, props.profile],
  () => {
    stop()
    shown.value = false
    start()
  },
)
onMounted(() => {
  document.addEventListener('visibilitychange', visibility)
  start()
})
onBeforeUnmount(() => {
  document.removeEventListener('visibilitychange', visibility)
  stop()
})
</script>

<template>
  <div ref="host" class="video">
    <span v-if="state?.state === 'error'" class="note error" :title="state.reason ?? ''">{{ t('state.error') }}</span>
    <span v-else-if="!shown" class="note">{{ t('state.starting') }}</span>
  </div>
</template>

<style scoped>
.video {
  position: relative;
  width: 100%;
  height: 100%;
}
.video :deep(canvas) {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.note {
  position: absolute;
  inset: auto 0 8px;
  z-index: 1;
  text-align: center;
  font-size: 12px;
  color: var(--text-2);
}
.error {
  color: var(--danger);
}
</style>
