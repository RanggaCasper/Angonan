<script setup lang="ts">
withDefaults(defineProps<{ variant?: 'solid' | 'quiet' | 'danger' | 'active'; size?: 's' | 'm'; icon?: boolean }>(), {
  variant: 'quiet',
  size: 'm',
  icon: false,
})
</script>

<template>
  <button type="button" class="btn" :class="[variant, size, { icon }]"><slot /></button>
</template>

<style scoped>
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 34px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--panel-2);
  color: var(--text);
  font-weight: 500;
  white-space: nowrap;
  cursor: pointer;
  transition: background 0.12s, border-color 0.12s;
}
.btn:hover:not(:disabled) {
  border-color: var(--teal);
}
.btn:active:not(:disabled) {
  background: var(--console);
}
.btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.s {
  min-height: 28px;
  padding: 0 9px;
  font-size: 13px;
}
.icon {
  padding: 0;
  width: 34px;
}
.icon.s {
  width: 28px;
}
.solid {
  background: var(--teal);
  border-color: var(--teal);
  color: var(--on-accent);
  font-weight: 600;
}
.solid:hover:not(:disabled) {
  background: #3fcca9;
}
.active {
  background: var(--lime);
  border-color: var(--lime);
  color: var(--on-accent);
  font-weight: 600;
}
.danger {
  background: transparent;
  border-color: var(--danger);
  color: var(--danger);
}
.danger:hover:not(:disabled) {
  background: color-mix(in srgb, var(--danger) 16%, transparent);
  border-color: var(--danger);
}
</style>
