<script setup lang="ts">
import type { Device } from '#layers/devices'
import VideoCanvas from './VideoCanvas.vue'

defineProps<{ id: string; device: Device }>()
</script>

<template>
  <VideoCanvas :id="id" profile="thumb" />
</template>
