<script setup lang="ts">
import { emit as emitBus, reportError, useT } from '#layers/core'
import { UiButton, UiDialog, UiField } from '#layers/ui'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { commands, type WirelessService } from '../generated/devices'
import { useDevicesStore } from '../stores/devices'

const emit = defineEmits<{ close: [] }>()
const t = useT('devices')
const store = useDevicesStore()
const services = shallowRef<WirelessService[]>([])
const address = ref('')
const pairAddress = ref('')
const code = ref('')
const usb = ref('')
const busy = ref(false)
const usbDevices = computed(() => store.all.filter((d) => d.transport === 'usb' && d.state === 'online'))
const wireless = computed(() => store.all.filter((d) => d.transport === 'tcp'))
const found = computed(() => services.value.filter((s) => s.kind !== 'pairing' && !wireless.value.some((d) => d.id === s.address)))
const pairing = computed(() => services.value.filter((s) => s.kind === 'pairing'))

async function scan(): Promise<void> {
  try {
    services.value = await commands.wirelessServices()
  } catch {
    // Old adb servers have no mDNS; everything else still works.
    services.value = []
  }
}
let timer: ReturnType<typeof setInterval> | undefined
onMounted(() => {
  void scan()
  timer = setInterval(() => void scan(), 3000)
})
onBeforeUnmount(() => clearInterval(timer))

async function attempt(action: () => Promise<unknown>, message: string): Promise<boolean> {
  busy.value = true
  try {
    await action()
    emitBus('core:notice', { kind: 'success', message })
    return true
  } catch (e) {
    reportError(e)
    return false
  } finally {
    busy.value = false
  }
}

const connect = (to: string): Promise<boolean> => attempt(() => commands.wirelessConnect(to), t('wireless.connected', { address: to }))
const disconnect = (id: string): Promise<boolean> => attempt(() => commands.wirelessDisconnect(id), t('wireless.disconnected'))

async function pair(): Promise<void> {
  if (await attempt(() => commands.wirelessPair(pairAddress.value, code.value), t('wireless.paired'))) code.value = ''
}

async function enable(): Promise<void> {
  if (usb.value) await attempt(() => commands.wirelessEnable(usb.value), t('wireless.enabled'))
}
</script>

<template>
  <UiDialog :title="t('wireless.title')" :close-label="t('close')" width="600px" @close="emit('close')">
    <section>
      <h3>{{ t('wireless.fromUsb') }}</h3>
      <p class="muted">{{ t('wireless.fromUsbHint') }}</p>
      <div class="row">
        <select v-model="usb" :aria-label="t('wireless.usbDevice')">
          <option value="">{{ t('wireless.usbDevice') }}</option>
          <option v-for="d in usbDevices" :key="d.id" :value="d.id">{{ store.nameOf(d.id) }}</option>
        </select>
        <UiButton :disabled="!usb || busy" @click="enable">{{ t('wireless.enable') }}</UiButton>
      </div>
    </section>
    <section>
      <h3>{{ t('wireless.pairTitle') }}</h3>
      <p class="muted">{{ t('wireless.pairHint') }}</p>
      <div v-if="pairing.length" class="row">
        <UiButton v-for="s in pairing" :key="s.address" size="s" @click="pairAddress = s.address">{{ s.address }}</UiButton>
      </div>
      <div class="row">
        <UiField v-slot="{ id }" :label="t('wireless.address')"><input :id="id" v-model="pairAddress" class="mono" placeholder="192.168.1.5:37123" /></UiField>
        <UiField v-slot="{ id }" :label="t('wireless.code')"><input :id="id" v-model="code" class="mono" inputmode="numeric" maxlength="6" /></UiField>
        <UiButton :disabled="!pairAddress || code.length !== 6 || busy" @click="pair">{{ t('wireless.pair') }}</UiButton>
      </div>
    </section>
    <section>
      <h3>{{ t('wireless.connectTitle') }}</h3>
      <div v-if="found.length" class="row">
        <UiButton v-for="s in found" :key="s.address" size="s" :disabled="busy" @click="connect(s.address)">{{ s.address }}</UiButton>
      </div>
      <p v-else class="muted">{{ t('wireless.searching') }}</p>
      <div class="row">
        <UiField v-slot="{ id }" :label="t('wireless.address')"><input :id="id" v-model="address" class="mono" placeholder="192.168.1.5:5555" @keydown.enter="connect(address)" /></UiField>
        <UiButton variant="solid" :disabled="!address || busy" @click="connect(address)">{{ t('wireless.connect') }}</UiButton>
      </div>
    </section>
    <section v-if="wireless.length">
      <h3>{{ t('wireless.current') }}</h3>
      <div v-for="d in wireless" :key="d.id" class="row">
        <span class="grow">{{ store.nameOf(d.id) }} <span class="mono muted">{{ d.id }}</span></span>
        <UiButton size="s" :disabled="busy" @click="disconnect(d.id)">{{ t('wireless.disconnect') }}</UiButton>
      </div>
    </section>
  </UiDialog>
</template>

<style scoped>
section {
  display: grid;
  gap: 8px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--line);
}
section:last-child {
  border: 0;
  padding: 0;
}
h3 {
  font-size: 14px;
}
p {
  margin: 0;
  font-size: 13px;
}
.row {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 8px;
}
.row > :deep(.field),
.grow {
  flex: 1;
}
select {
  flex: 1;
  height: 34px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
}
</style>
