<script setup lang="ts">
import { contributionsOf, SlotOutlet, useT } from '#layers/core'
import { BrandLogo } from '#layers/ui'
import { computed, ref, watch } from 'vue'
import { RouterLink, useRoute } from 'vue-router'

const t = useT('app')
const route = useRoute()
const nav = contributionsOf('app.nav')
const panels = contributionsOf('app.sidebar')
const page = computed(() => panels.value.filter((p) => p.path === route.path))

const KEY = 'app.sidebar'
const collapsed = ref(localStorage.getItem(KEY) === 'collapsed')
watch(collapsed, (c) => localStorage.setItem(KEY, c ? 'collapsed' : 'open'))
</script>

<template>
  <aside class="sidebar" :class="{ collapsed }">
    <div class="brand">
      <button
        type="button"
        class="toggle"
        :aria-expanded="!collapsed"
        :title="t(collapsed ? 'sidebar.open' : 'sidebar.close')"
        :aria-label="t(collapsed ? 'sidebar.open' : 'sidebar.close')"
        @click="collapsed = !collapsed"
      >
        {{ collapsed ? '«' : '»' }}
      </button>
      <BrandLogo v-if="!collapsed" />
    </div>
    <template v-if="!collapsed">
      <div class="status"><SlotOutlet name="app.status" /></div>
      <nav :aria-label="t('nav')">
        <RouterLink v-for="n in nav" :key="n.id" :to="n.to">{{ n.label() }}</RouterLink>
      </nav>
      <div class="body">
        <component :is="p.component" v-for="p in page" :key="p.id" />
      </div>
    </template>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  flex: none;
  width: 300px;
  min-height: 0;
  border-left: 1px solid var(--line);
  background: var(--panel);
}
.collapsed {
  width: 40px;
}
.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
  height: 56px;
  padding: 0 14px 0 6px;
  background: linear-gradient(120deg, color-mix(in srgb, var(--teal) 30%, var(--panel)), var(--panel) 75%);
  border-bottom: 1px solid var(--line);
}
.collapsed .brand {
  padding: 0 6px;
  background: none;
}
.toggle {
  flex: none;
  width: 28px;
  height: 28px;
  border: 0;
  border-radius: 6px;
  background: none;
  color: var(--text-2);
  font-size: 16px;
  cursor: pointer;
}
.toggle:hover {
  background: var(--panel-2);
  color: var(--text);
}
.status {
  flex: none;
  padding: 9px 14px;
  border-bottom: 1px solid var(--line);
  font-size: 13px;
}
nav {
  display: flex;
  flex-wrap: wrap;
  flex: none;
  gap: 0 2px;
  padding: 0 8px;
  border-bottom: 1px solid var(--line);
}
a {
  display: inline-flex;
  align-items: center;
  height: 38px;
  padding: 0 9px;
  border-bottom: 2px solid transparent;
  color: var(--text-2);
  text-decoration: none;
  font-weight: 500;
  font-size: 13px;
}
a:hover {
  color: var(--text);
}
a.router-link-exact-active {
  color: var(--text);
  border-color: var(--teal);
}
.body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}
</style>
