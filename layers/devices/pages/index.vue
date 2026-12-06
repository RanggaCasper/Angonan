<script setup lang="ts">
import { SlotOutlet, useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { onBeforeUnmount, onMounted, ref } from 'vue'
import DeviceDetails from '../components/DeviceDetails.vue'
import DeviceGrid from '../components/DeviceGrid.vue'
import { useDevicesStore } from '../stores/devices'

const t = useT('devices')
const store = useDevicesStore()
const detailsOf = ref<string | null>(null)

function keys(event: KeyboardEvent): void {
  const el = event.target as HTMLElement
  if (el.closest('input:not([type=checkbox]), textarea, select, dialog')) return
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a') {
    event.preventDefault()
    store.selectVisible()
  } else if (event.key === 'Escape') {
    store.clearSelection()
  }
}
onMounted(() => window.addEventListener('keydown', keys))
onBeforeUnmount(() => window.removeEventListener('keydown', keys))
</script>

<template>
  <div class="page">
    <section>
      <SlotOutlet name="devices.banner" />
      <DeviceGrid v-if="store.visible.length" class="fill" :devices="store.visible" :size="store.tileSize" @details="detailsOf = $event" />
      <div v-else class="empty fill">
        <div v-if="store.adb && !store.adb.running">
          <h2>{{ t('empty.adbTitle') }}</h2>
          <p class="muted">{{ t('empty.adbText') }}</p>
          <p v-if="store.adb.detail" class="mono muted selectable">{{ store.adb.detail }}</p>
          <UiButton variant="solid" @click="store.restartAdb()">{{ t('adb.restart') }}</UiButton>
        </div>
        <div v-else-if="store.all.length">
          <h2>{{ t('empty.filteredTitle') }}</h2>
          <p class="muted">{{ t('empty.filteredText') }}</p>
        </div>
        <div v-else-if="store.ready">
          <h2>{{ t('empty.title') }}</h2>
          <ol class="muted">
            <li>{{ t('empty.step1') }}</li>
            <li>{{ t('empty.step2') }}</li>
            <li>{{ t('empty.step3') }}</li>
          </ol>
        </div>
      </div>
    </section>
    <DeviceDetails v-if="detailsOf" :id="detailsOf" :key="detailsOf" @close="detailsOf = null" />
  </div>
</template>

<style scoped>
.page {
  height: 100%;
  min-height: 0;
}
section {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-width: 0;
  min-height: 0;
}
.fill {
  flex: 1;
  min-height: 0;
}
.empty {
  display: grid;
  place-items: center;
  background: var(--console);
  padding: 24px;
}
.empty > div {
  max-width: 480px;
}
ol {
  display: grid;
  gap: 8px;
  padding-left: 20px;
}
</style>
