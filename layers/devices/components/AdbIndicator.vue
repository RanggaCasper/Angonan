<script setup lang="ts">
import { useT } from '#layers/core'
import { UiStatus } from '#layers/ui'
import { useDevicesStore } from '../stores/devices'

const t = useT('devices')
const store = useDevicesStore()
</script>

<template>
  <span class="adb">
    <span class="num">{{ t('online', { n: store.onlineCount, total: store.all.length }) }}</span>
    <UiStatus v-if="store.adb" :tone="store.adb.running ? 'lime' : 'danger'" :label="t(store.adb.running ? 'adb.running' : 'adb.down')" :title="store.adb.detail ?? ''" />
  </span>
</template>

<style scoped>
.adb {
  display: inline-flex;
  align-items: center;
  gap: 14px;
}
</style>
