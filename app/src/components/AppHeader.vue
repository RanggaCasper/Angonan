<script setup lang="ts">
import { contributionsOf, SlotOutlet, useT } from '#layers/core'
import { BrandLogo } from '#layers/ui'
import { RouterLink } from 'vue-router'

const nav = contributionsOf('app.nav')
const t = useT('app')
</script>

<template>
  <header>
    <BrandLogo />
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
