<script setup lang="ts">
import { dismissToast, useToasts } from '../composables/toasts'

defineProps<{ closeLabel: string }>()
const toasts = useToasts()
</script>

<template>
  <div class="toasts" aria-live="polite">
    <TransitionGroup name="t">
      <div v-for="t in toasts" :key="t.id" class="toast" :class="t.kind" :role="t.kind === 'error' ? 'alert' : 'status'">
        <div>
          <strong>{{ t.message }}</strong>
          <p v-if="t.detail" class="mono muted selectable">{{ t.detail }}</p>
        </div>
        <button type="button" :aria-label="closeLabel" @click="dismissToast(t.id)">✕</button>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.toasts {
  position: fixed;
  right: 16px;
  bottom: 16px;
  z-index: 50;
  display: grid;
  gap: 8px;
  width: min(380px, calc(100vw - 32px));
}
.toast {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  padding: 11px 12px;
  border: 1px solid var(--line);
  border-left: 3px solid var(--teal);
  border-radius: var(--radius);
  background: var(--panel-2);
  box-shadow: 0 8px 24px rgb(0 0 0 / 40%);
}
.toast.error {
  border-left-color: var(--danger);
}
.toast.warning {
  border-left-color: var(--beacon);
}
.toast.success {
  border-left-color: var(--lime);
}
strong {
  font-weight: 500;
}
p {
  margin: 4px 0 0;
  max-height: 72px;
  overflow: auto;
  overflow-wrap: anywhere;
  font-size: 11px;
}
button {
  align-self: start;
  border: 0;
  background: none;
  color: var(--text-2);
  cursor: pointer;
}
.t-enter-active,
.t-leave-active {
  transition: opacity 0.15s, transform 0.15s;
}
.t-enter-from,
.t-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>
