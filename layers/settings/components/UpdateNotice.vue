<script setup lang="ts">
import { useT } from '#layers/core'
import { UiButton } from '#layers/ui'
import { checkState, latest, openRelease } from '../src/update'

const t = useT('settings')
</script>

<template>
  <UiButton v-if="checkState === 'available' && latest" size="s" variant="solid" :title="t('update.open')" @click="openRelease">
    {{ t('update.badge', { version: latest.version }) }}
  </UiButton>
</template>
