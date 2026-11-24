<script setup lang="ts">
import { UiBadge } from '#layers/ui'
import { useGroupsStore } from '../stores/groups'

defineProps<{ id: string }>()
const groups = useGroupsStore()
</script>

<template>
  <UiBadge v-for="l in groups.labelsOf(id)" :key="l" tone="teal" class="label">{{ l }}</UiBadge>
</template>

<style scoped>
.label {
  background: rgb(6 12 10 / 78%);
}
</style>
