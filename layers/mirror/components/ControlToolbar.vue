<script setup lang="ts">
import { emit, isModuleEnabled, reportError, SlotOutlet, useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { ref } from 'vue'
import { commands, type KeyAction } from '../generated/control'

const props = defineProps<{ id: string; disabled: boolean }>()
const stats = defineModel<boolean>('stats', { required: true })
const t = useT('mirror')
const canControl = isModuleEnabled('control')
const busy = ref(false)

const KEYS: { action: KeyAction; path: string }[] = [
  { action: 'back', path: 'M15 5 8 12l7 7' },
  { action: 'home', path: 'M4 11 12 4l8 7v9H4z' },
  { action: 'recent', path: 'M5 5h14v14H5z' },
  { action: 'volDown', path: 'M4 9v6h4l5 4V5L8 9zM17 12h4' },
  { action: 'volUp', path: 'M4 9v6h4l5 4V5L8 9zM17 12h4M19 10v4' },
  { action: 'power', path: 'M12 3v9M7 6.5a7 7 0 1 0 10 0' },
]

function press(action: KeyAction): void {
  commands.keyAction(props.id, action).catch(reportError)
}

function rotate(): void {
  commands.rotate(props.id).catch(reportError)
}

async function screenshot(): Promise<void> {
  busy.value = true
  try {
    const shot = await commands.screenshot(props.id)
    emit('core:notice', { kind: 'success', message: t('screenshotSaved', { path: shot.path }) })
  } catch (e) {
    reportError(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <nav class="toolbar" :aria-label="t('toolbar')">
    <template v-if="canControl">
      <UiButton v-for="k in KEYS" :key="k.action" icon :disabled="disabled" :title="t(`key.${k.action}`)" :aria-label="t(`key.${k.action}`)" @click="press(k.action)">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="k.path" /></svg>
      </UiButton>
      <UiButton icon :disabled="disabled" :title="t('rotate')" :aria-label="t('rotate')" @click="rotate">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 11a8 8 0 1 0-2.3 5.7M20 5v6h-6" /></svg>
      </UiButton>
      <UiButton icon :disabled="disabled || busy" :title="t('screenshot')" :aria-label="t('screenshot')" @click="screenshot">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 8h4l2-3h4l2 3h4v11H4zM12 16.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7" /></svg>
      </UiButton>
    </template>
    <UiButton size="s" :variant="stats ? 'solid' : 'quiet'" :aria-pressed="stats" @click="stats = !stats">{{ t('stats') }}</UiButton>
    <SlotOutlet :id="id" name="mirror.toolbar" />
  </nav>
</template>

<style scoped>
.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 8px;
  border-top: 1px solid var(--line);
  background: var(--panel);
}
svg {
  width: 18px;
  height: 18px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
