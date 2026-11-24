<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef } from 'vue'

withDefaults(defineProps<{ title: string; closeLabel: string; width?: string }>(), { width: '520px' })
const emit = defineEmits<{ close: [] }>()
const dialog = useTemplateRef<HTMLDialogElement>('dialog')

// The native dialog provides focus trapping and Escape.
onMounted(() => dialog.value?.showModal?.())
onBeforeUnmount(() => dialog.value?.close?.())
</script>

<template>
  <dialog ref="dialog" :style="{ width }" :aria-label="title" @cancel.prevent="emit('close')" @mousedown.self="emit('close')">
    <div class="box">
      <header>
        <h2>{{ title }}</h2>
        <button type="button" class="x" :aria-label="closeLabel" @click="emit('close')">✕</button>
      </header>
      <div class="body"><slot /></div>
      <footer v-if="$slots.actions"><slot name="actions" /></footer>
    </div>
  </dialog>
</template>

<style scoped>
dialog {
  max-width: calc(100vw - 32px);
  max-height: calc(100vh - 32px);
  padding: 0;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--panel);
  color: var(--text);
}
dialog::backdrop {
  background: rgb(4 10 8 / 70%);
}
.box {
  display: flex;
  flex-direction: column;
  max-height: calc(100vh - 34px);
}
header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 16px;
  border-bottom: 1px solid var(--line);
}
h2 {
  font-size: 17px;
}
.x {
  width: 30px;
  height: 30px;
  border: 0;
  border-radius: 6px;
  background: none;
  color: var(--text-2);
  cursor: pointer;
}
.x:hover {
  background: var(--panel-2);
  color: var(--text);
}
.body {
  display: grid;
  gap: 14px;
  padding: 16px;
  overflow: auto;
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid var(--line);
}
</style>
