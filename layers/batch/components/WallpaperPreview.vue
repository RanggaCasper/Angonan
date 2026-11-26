<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { drawWallpaper, loadArt, type Art, type Look, type Plate } from '../src/wallpaper'

const props = defineProps<{ plate: Plate; look: Look; width: number; height: number; label: string }>()
const canvas = ref<HTMLCanvasElement | null>(null)
const art = ref<Art | null>(null)
let resize: ResizeObserver | null = null

/** Drawn at the size it is shown, from the same layout as the real picture. */
function draw(): void {
  const c = canvas.value
  if (!c || !art.value) return
  const w = Math.max(1, Math.round(c.clientWidth * (window.devicePixelRatio || 1)))
  const h = Math.round((w * props.height) / props.width)
  if (c.width !== w || c.height !== h) [c.width, c.height] = [w, h]
  const ctx = c.getContext('2d')
  if (ctx) drawWallpaper(ctx, w, h, props.plate, props.look, art.value)
}

onMounted(async () => {
  resize = new ResizeObserver(draw)
  if (canvas.value) resize.observe(canvas.value)
  art.value = await loadArt().catch(() => null)
  draw()
})
onBeforeUnmount(() => resize?.disconnect())
watch(() => [props.plate, props.look, props.width, props.height], draw, { deep: true })
</script>

<template>
  <figure>
    <canvas ref="canvas" role="img" :aria-label="label" :style="{ aspectRatio: `${width} / ${height}` }" />
    <figcaption>
      <span>{{ label }}</span>
      <span class="mono muted">{{ width }}×{{ height }}</span>
    </figcaption>
  </figure>
</template>

<style scoped>
figure {
  display: grid;
  gap: 8px;
  margin: 0;
}
canvas {
  display: block;
  width: 100%;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--panel);
}
figcaption {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  min-width: 0;
}
figcaption span:first-child {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
