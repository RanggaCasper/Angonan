<script setup lang="ts">
import { toneColor, type Tone } from '../composables/tone'

// The label is required: status is never told by colour alone.
defineProps<{ tone: Tone; label: string }>()
</script>

<template>
  <span class="status"><i class="dot" :style="{ background: toneColor[tone] }" aria-hidden="true" />{{ label }}</span>
</template>

<style scoped>
.status {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  color: var(--text-2);
  white-space: nowrap;
}
.dot {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
}
</style>
