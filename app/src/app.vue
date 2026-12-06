<script setup lang="ts">
import { contributionsOf, SlotOutlet, useBus } from '#layers/core'
import { showToast, UiToasts } from '#layers/ui'
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import AppSidebar from './components/AppSidebar.vue'
import { useBoot } from './components/boot'

const route = useRoute()
const bare = contributionsOf('app.bareRoute')
const isBare = computed(() => bare.value.some((b) => b.path === route.path))
const { t, ready, outdated } = useBoot()

useBus('core:error', (e) => showToast('error', e.message, e.detail))
useBus('core:notice', (e) => showToast(e.kind ?? 'info', e.message))
</script>

<template>
  <div class="app" :class="{ bare: isBare }">
    <div class="main">
      <p v-if="outdated.length && !isBare" class="warn" role="status">{{ t('moduleMismatch', { modules: outdated.join(', ') }) }}</p>
      <div class="content"><NuxtPage v-if="ready" /></div>
    </div>
    <AppSidebar v-if="!isBare" />
    <SlotOutlet name="app.overlay" />
    <UiToasts :close-label="t('close')" />
  </div>
</template>

<style scoped>
.app {
  display: flex;
  height: 100%;
}
.main {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.content {
  flex: 1;
  min-height: 0;
}
.warn {
  margin: 0;
  padding: 7px 14px;
  background: color-mix(in srgb, var(--beacon) 18%, var(--panel));
}
</style>
