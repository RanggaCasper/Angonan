<script setup lang="ts">
import { contributionsOf, SlotOutlet, useT } from '#layers/core'
import { RouterLink } from 'vue-router'

const nav = contributionsOf('app.nav')
const t = useT('app')
</script>

<template>
  <header>
    <span class="brand">
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <rect v-for="i in 9" :key="i" :x="2 + ((i - 1) % 3) * 7" :y="2 + Math.floor((i - 1) / 3) * 7" width="6" height="6" rx="1.6" :class="{ mid: i === 5 }" />
      </svg>
      Angonan
    </span>
    <nav :aria-label="t('nav')">
      <RouterLink v-for="n in nav" :key="n.id" :to="n.to">{{ n.label() }}</RouterLink>
    </nav>
    <span class="spacer" />
    <SlotOutlet name="app.status" />
  </header>
</template>

<style scoped>
header {
  display: flex;
  align-items: center;
  gap: 22px;
  height: 52px;
  flex: none;
  padding: 0 16px;
  background: var(--panel);
  border-bottom: 1px solid var(--line);
}
.brand {
  display: inline-flex;
  align-items: center;
  gap: 9px;
  font: 600 18px/1 var(--font-display);
  letter-spacing: -0.01em;
}
svg {
  width: 22px;
  height: 22px;
  fill: var(--teal);
}
.mid {
  fill: var(--lime);
}
nav {
  display: flex;
  gap: 4px;
  height: 100%;
}
a {
  display: inline-flex;
  align-items: center;
  padding: 0 12px;
  border-bottom: 2px solid transparent;
  color: var(--text-2);
  text-decoration: none;
  font-weight: 500;
}
a:hover {
  color: var(--text);
}
a.router-link-exact-active {
  color: var(--text);
  border-color: var(--teal);
}
.spacer {
  flex: 1;
}
</style>
