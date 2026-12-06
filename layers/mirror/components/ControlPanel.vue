<script setup lang="ts">
import { emit, isModuleEnabled, reportError, SlotOutlet, useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { computed, ref, watch } from 'vue'
import { commands, type KeyAction } from '../generated/control'

const props = defineProps<{ id: string; disabled: boolean }>()
const stats = defineModel<boolean>('stats', { required: true })
const t = useT('mirror')
const devices = useDevicesStore()
const canControl = isModuleEnabled('control')
const busy = ref(false)
const name = computed(() => devices.nameOf(props.id))
const model = computed(() => devices.byId.get(props.id)?.model ?? '')

const KEY = 'mirror.panel'
const collapsed = ref(localStorage.getItem(KEY) === 'collapsed')
watch(collapsed, (c) => localStorage.setItem(KEY, c ? 'collapsed' : 'open'))

const PATHS = {
  back: 'M15 5 8 12l7 7',
  home: 'M4 11 12 4l8 7v9H4z',
  recent: 'M5 5h14v14H5z',
  volDown: 'M4 9v6h4l5 4V5L8 9zM17 12h4',
  volUp: 'M4 9v6h4l5 4V5L8 9zM17 12h4M19 10v4',
  power: 'M12 3v9M7 6.5a7 7 0 1 0 10 0',
  rotate: 'M20 11a8 8 0 1 0-2.3 5.7M20 5v6h-6',
  screenshot: 'M4 8h4l2-3h4l2 3h4v11H4zM12 16.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7',
  stats: 'M5 19V11M12 19V5M19 19v-6',
} as const
/** Keys listed with the functions; the navigation keys sit at the bottom, as on the phone. */
const FUNCTION_KEYS: KeyAction[] = ['volUp', 'volDown', 'power']
const NAV_KEYS: KeyAction[] = ['recent', 'home', 'back']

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
  <aside class="panel" :class="{ collapsed }">
    <header>
      <div v-if="!collapsed" class="who">
        <strong class="name" :title="name">{{ name }}</strong>
        <span class="mono muted" :title="id">{{ model && model !== name ? `${model} · ${id}` : id }}</span>
      </div>
      <button
        type="button"
        class="toggle"
        :aria-expanded="!collapsed"
        :title="t(collapsed ? 'panel.open' : 'panel.close')"
        :aria-label="t(collapsed ? 'panel.open' : 'panel.close')"
        @click="collapsed = !collapsed"
      >
        {{ collapsed ? '«' : '»' }}
      </button>
    </header>

    <nav v-if="!collapsed" class="functions" :aria-label="t('toolbar')">
      <h2>{{ t('panel.functions') }}</h2>
      <template v-if="canControl">
        <button type="button" class="fn" :disabled="disabled" @click="rotate">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="PATHS.rotate" /></svg>{{ t('rotate') }}
        </button>
        <button type="button" class="fn" :disabled="disabled || busy" @click="screenshot">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="PATHS.screenshot" /></svg>{{ t('screenshot') }}
        </button>
        <button v-for="k in FUNCTION_KEYS" :key="k" type="button" class="fn" :disabled="disabled" @click="press(k)">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="PATHS[k]" /></svg>{{ t(`key.${k}`) }}
        </button>
      </template>
      <button type="button" class="fn" :class="{ on: stats }" :aria-pressed="stats" @click="stats = !stats">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="PATHS.stats" /></svg>{{ t('stats') }}
      </button>
      <div class="more"><SlotOutlet :id="id" name="mirror.toolbar" /></div>
    </nav>
    <span v-else class="spacer" />

    <nav v-if="canControl" class="keys" :aria-label="t('navKeys')">
      <button
        v-for="k in NAV_KEYS"
        :key="k"
        type="button"
        :disabled="disabled"
        :title="t(`key.${k}`)"
        :aria-label="t(`key.${k}`)"
        @click="press(k)"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="PATHS[k]" /></svg>
      </button>
    </nav>
  </aside>
</template>

<style scoped>
.panel {
  display: flex;
  flex-direction: column;
  width: 230px;
  min-height: 0;
  border-left: 1px solid var(--line);
  background: var(--panel);
}
.collapsed {
  width: 44px;
}
header {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  flex: none;
  padding: 10px 6px 10px 12px;
  border-bottom: 1px solid var(--line);
  background: linear-gradient(120deg, color-mix(in srgb, var(--teal) 30%, var(--panel)), var(--panel) 80%);
}
.collapsed header {
  padding: 8px;
  background: none;
}
.who {
  display: grid;
  flex: 1;
  min-width: 0;
}
.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-display);
  font-size: 16px;
}
.who .mono {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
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
.functions {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 8px 6px;
}
h2 {
  padding: 2px 8px 6px;
  color: var(--text-2);
  font-family: var(--font-ui);
  font-size: 11.5px;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.fn,
.more :deep(.btn) {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: 10px;
  width: 100%;
  min-height: 34px;
  padding: 0 8px;
  border: 0;
  border-radius: 6px;
  background: none;
  color: var(--text);
  font-size: 13.5px;
  font-weight: 400;
  text-align: left;
  cursor: pointer;
}
.fn:hover:not(:disabled),
.more :deep(.btn:hover:not(:disabled)) {
  background: var(--panel-2);
}
.fn:disabled {
  opacity: 0.45;
  cursor: default;
}
.fn.on {
  background: var(--console);
  box-shadow: inset 3px 0 0 var(--teal);
}
.more {
  display: flex;
  flex-direction: column;
}
.spacer {
  flex: 1;
}
.keys {
  display: flex;
  justify-content: space-around;
  flex: none;
  padding: 6px;
  border-top: 1px solid var(--line);
}
.collapsed .keys {
  flex-direction: column;
  align-items: center;
  gap: 4px;
}
.keys button {
  display: grid;
  place-items: center;
  width: 40px;
  height: 36px;
  border: 0;
  border-radius: 6px;
  background: none;
  color: var(--text);
  cursor: pointer;
}
.keys button:hover:not(:disabled) {
  background: var(--panel-2);
}
.keys button:disabled {
  opacity: 0.45;
  cursor: default;
}
svg {
  flex: none;
  width: 18px;
  height: 18px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
