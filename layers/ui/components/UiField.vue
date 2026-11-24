<script setup lang="ts">
import { useId } from 'vue'

defineProps<{ label: string; hint?: string }>()
const id = useId()
</script>

<template>
  <div class="field">
    <label :for="id">{{ label }}</label>
    <slot :id="id" />
    <p v-if="hint" class="muted">{{ hint }}</p>
  </div>
</template>

<style scoped>
.field {
  display: grid;
  gap: 5px;
}
label {
  font-size: 13px;
  font-weight: 500;
}
p {
  margin: 0;
  font-size: 12px;
}
.field :deep(input:not([type='checkbox'])),
.field :deep(select),
.field :deep(textarea) {
  width: 100%;
  min-height: 34px;
  padding: 6px 10px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
  user-select: text;
}
.field :deep(textarea) {
  resize: vertical;
  min-height: 110px;
}
</style>
