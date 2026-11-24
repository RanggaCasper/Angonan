<script setup lang="ts">
import { toneColor, type Tone } from '../composables/tone'

withDefaults(defineProps<{ tone?: Tone; solid?: boolean }>(), { tone: 'muted', solid: false })
</script>

<template>
  <span class="badge" :class="{ solid }" :style="{ '--tone': toneColor[tone] }"><slot /></span>
</template>

<style scoped>
.badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  max-width: 100%;
  padding: 1px 7px;
  border: 1px solid color-mix(in srgb, var(--tone) 55%, transparent);
  border-radius: 999px;
  color: var(--tone);
  font-size: 11px;
  font-weight: 600;
  line-height: 16px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.solid {
  background: var(--tone);
  color: var(--on-accent);
}
</style>
