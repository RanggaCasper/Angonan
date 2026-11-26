<script setup lang="ts">
import { isTauri, reportError, useT } from '#layers/core'
import { useDevicesStore } from '#layers/devices'
import { UiButton, UiField, UiStatus } from '#layers/ui'
import { computed, reactive, ref, shallowRef, watch } from 'vue'
import JobCard from '../components/JobCard.vue'
import WallpaperPreview from '../components/WallpaperPreview.vue'
import { commands, type WallpaperImage, type WallpaperScreens } from '../generated/batch'
import { useBatchStore } from '../stores/batch'
import { defaultLook, defaultPlateSettings, MODES, PALETTES, platesFor, renderPng, THEMES, type PlateDevice } from '../src/wallpaper'

const t = useT('batch')
const devices = useDevicesStore()
const batch = useBatchStore()
const settings = reactive(defaultPlateSettings())
const look = reactive(defaultLook())
const screens = ref<WallpaperScreens>('both')
const everyone = ref(false)
const confirming = ref(false)
const busy = ref(false)
const SCREENS: WallpaperScreens[] = ['both', 'home', 'lock']
/** Previews beyond this are not drawn; the pictures still are. */
const SHOWN = 24
const FALLBACK = { width: 1080, height: 2400 }

/** Numbered in the order of the device list, not in the order of clicking. */
const targets = computed(() => {
  const chosen = new Set(everyone.value ? devices.all.filter((d) => d.state === 'online').map((d) => d.id) : devices.selectedOnline)
  return devices.all.filter((d) => chosen.has(d.id)).map((d) => d.id)
})
const plateDevices = computed<PlateDevice[]>(() =>
  targets.value.map((id) => {
    const d = devices.byId.get(id)
    return { id, name: devices.nameOf(id), model: d?.model ?? null, android: d?.androidVersion ?? null }
  }),
)
/** Without targets the previews show made-up phones, so the design can be chosen first. */
const examples = computed<PlateDevice[]>(() =>
  ['R58N91', 'R58N92', 'R58N93'].map((id, i) => ({ id, name: t('wallpaper.example', { n: i + 1 }), model: 'Galaxy A15', android: '14' })),
)
const shown = computed(() => (plateDevices.value.length ? plateDevices.value : examples.value))
const plates = computed(() => platesFor(shown.value, settings))
const sizes = shallowRef(new Map<string, { width: number; height: number }>())
const sizeOf = (id: string): { width: number; height: number } => sizes.value.get(id) ?? FALLBACK
const lastJob = computed(() => batch.jobs.find((j) => j.spec.kind === 'wallpaper'))

async function measure(ids: string[]): Promise<void> {
  const missing = ids.filter((id) => !sizes.value.has(id))
  if (!missing.length || !isTauri()) return
  try {
    const next = new Map(sizes.value)
    for (const s of await commands.screenSizes(missing)) next.set(s.device, { width: s.width, height: s.height })
    sizes.value = next
  } catch (e) {
    reportError(e)
  }
}
watch(targets, (ids) => void measure(ids), { immediate: true })
watch([targets, screens], () => (confirming.value = false))

async function start(): Promise<void> {
  if (!targets.value.length || busy.value) return
  // The wallpaper on the phone is replaced and cannot be brought back.
  if (!confirming.value) {
    confirming.value = true
    return
  }
  confirming.value = false
  busy.value = true
  try {
    await measure(targets.value)
    const all = platesFor(plateDevices.value, settings)
    const images: WallpaperImage[] = []
    for (const [i, d] of plateDevices.value.entries()) {
      const { width, height } = sizeOf(d.id)
      images.push({ device: d.id, png: await renderPng(all[i]!, { ...look }, width, height) })
    }
    await batch.runWallpaper(images, screens.value, 8)
  } catch (e) {
    reportError(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="page">
    <form @submit.prevent="start">
      <h1>{{ t('wallpaper.title') }}</h1>

      <div class="group" role="group" :aria-label="t('wallpaper.mode')">
        <UiButton v-for="m in MODES" :key="m" size="s" :variant="settings.mode === m ? 'solid' : 'quiet'" :aria-pressed="settings.mode === m" @click="settings.mode = m">
          {{ t(`wallpaper.modes.${m}`) }}
        </UiButton>
      </div>

      <UiField v-slot="{ id }" :label="t('wallpaper.kicker')" :hint="t('wallpaper.kickerHint')">
        <input :id="id" v-model="settings.kicker" maxlength="24" />
      </UiField>
      <div v-if="settings.mode === 'sequence'" class="pair">
        <UiField v-slot="{ id }" :label="t('wallpaper.start')">
          <input :id="id" v-model.number="settings.start" type="number" min="0" max="99999" />
        </UiField>
        <UiField v-slot="{ id }" :label="t('wallpaper.digits')">
          <input :id="id" v-model.number="settings.digits" type="number" min="1" max="6" />
        </UiField>
      </div>
      <p v-if="settings.mode === 'sequence'" class="muted note">{{ t('wallpaper.orderHint') }}</p>
      <fieldset v-else class="names">
        <legend>{{ t('wallpaper.names') }}</legend>
        <p v-if="!plateDevices.length" class="muted note">{{ t('wallpaper.namesEmpty') }}</p>
        <label v-for="d in plateDevices" :key="d.id" class="name">
          <span class="mono muted" :title="d.id">{{ d.id }}</span>
          <input v-model="settings.custom[d.id]" :placeholder="d.name" maxlength="40" />
        </label>
      </fieldset>

      <div class="group" role="group" :aria-label="t('wallpaper.theme')">
        <button
          v-for="th in THEMES"
          :key="th"
          type="button"
          class="swatch"
          :aria-pressed="look.theme === th"
          :style="{ '--bg': PALETTES[th].background, '--fg': PALETTES[th].text, '--ac': PALETTES[th].accent }"
          @click="look.theme = th"
        >
          <i aria-hidden="true">07<b /></i>
          {{ t(`wallpaper.themes.${th}`) }}
        </button>
      </div>
      <label class="check"><input v-model="look.details" type="checkbox" /> {{ t('wallpaper.details') }}</label>
      <label class="check"><input v-model="look.shape" type="checkbox" /> {{ t('wallpaper.shape') }}</label>

      <UiField v-slot="{ id }" :label="t('wallpaper.screens')" :hint="t('wallpaper.screensHint')">
        <select :id="id" v-model="screens">
          <option v-for="s in SCREENS" :key="s" :value="s">{{ t(`wallpaper.screen.${s}`) }}</option>
        </select>
      </UiField>

      <label class="check"><input v-model="everyone" type="checkbox" /> {{ t('everyone') }}</label>
      <UiStatus :tone="targets.length ? 'lime' : 'muted'" :label="targets.length ? t('targets', { n: targets.length }) : t('noTargets')" />
      <UiButton :variant="confirming ? 'danger' : 'solid'" :disabled="!targets.length || busy" @click="start">
        {{ busy ? t('wallpaper.making') : confirming ? t('wallpaper.confirm', { n: targets.length }) : t('wallpaper.apply', { n: targets.length }) }}
      </UiButton>
      <JobCard v-if="lastJob" :job="lastJob" />
    </form>

    <section :aria-label="t('wallpaper.preview')">
      <header>
        <h2>{{ t('wallpaper.preview') }}</h2>
        <span v-if="!plateDevices.length" class="muted">{{ t('wallpaper.examples') }}</span>
        <span v-else-if="shown.length > SHOWN" class="muted">{{ t('wallpaper.more', { n: shown.length - SHOWN }) }}</span>
      </header>
      <div class="grid">
        <WallpaperPreview
          v-for="(d, i) in shown.slice(0, SHOWN)"
          :key="d.id"
          :plate="plates[i]!"
          :look="look"
          :width="sizeOf(d.id).width"
          :height="sizeOf(d.id).height"
          :label="d.name"
        />
      </div>
    </section>
  </div>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: 400px minmax(0, 1fr);
  height: 100%;
  min-height: 0;
}
form,
section {
  display: grid;
  align-content: start;
  gap: 14px;
  min-height: 0;
  overflow-y: auto;
  padding: 18px;
}
form {
  background: var(--panel);
  border-right: 1px solid var(--line);
}
h1 {
  font-size: 22px;
}
h2 {
  font-size: 16px;
}
header {
  display: flex;
  align-items: baseline;
  gap: 12px;
}
.group {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.pair {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}
.note {
  margin: -6px 0 0;
  font-size: 12px;
}
.names {
  display: grid;
  gap: 6px;
  max-height: 260px;
  overflow-y: auto;
  margin: 0;
  padding: 0;
  border: 0;
}
legend {
  padding: 0 0 5px;
  font-size: 13px;
  font-weight: 500;
}
.name {
  display: grid;
  grid-template-columns: 120px minmax(0, 1fr);
  align-items: center;
  gap: 8px;
}
.name span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.swatch {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 4px 10px 4px 4px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--panel-2);
  cursor: pointer;
}
.swatch[aria-pressed='true'] {
  border-color: var(--teal);
  box-shadow: inset 0 0 0 1px var(--teal);
}
.swatch i {
  display: inline-flex;
  align-items: flex-end;
  gap: 2px;
  height: 26px;
  padding: 0 6px 4px;
  border-radius: 5px;
  background: var(--bg);
  color: var(--fg);
  font: 600 15px/1 var(--font-display);
  font-style: normal;
  letter-spacing: -0.04em;
}
.swatch b {
  width: 4px;
  height: 4px;
  margin-bottom: 1px;
  border-radius: 50%;
  background: var(--ac);
}
.check {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}
.check input {
  accent-color: var(--lime);
}
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
  gap: 18px;
}
</style>
