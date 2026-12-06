<script setup lang="ts">
import { isModuleEnabled, reportError, saveSettings, useSettings, useT, type Settings } from '#layers/core'
import { UiButton } from '#layers/ui'
import { computed, ref } from 'vue'

const t = useT('mirror')
const settings = useSettings()
const on = computed(() => settings.value?.screenOffUsb ?? false)
const saving = ref(false)
// The switch lives in the backend's control module; without it nothing turns screens off.
const available = isModuleEnabled('control')

async function toggle(): Promise<void> {
  if (!settings.value) return
  saving.value = true
  try {
    const next = JSON.parse(JSON.stringify(settings.value)) as Settings
    next.screenOffUsb = !next.screenOffUsb
    await saveSettings(next)
  } catch (e) {
    reportError(e)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <UiButton
    v-if="available"
    size="s"
    :variant="on ? 'active' : 'quiet'"
    :disabled="!settings || saving"
    :aria-pressed="on"
    :title="t('screenOff.hint')"
    @click="toggle"
  >
    {{ on ? t('screenOff.on') : t('screenOff.off') }}
  </UiButton>
</template>
