<script setup lang="ts">
import type { Component } from 'vue'
import { contributionsOf, type SlotName } from '../src/contributions'

defineOptions({ inheritAttrs: false })
const props = defineProps<{ name: SlotName }>()
const entries = contributionsOf(props.name)
const componentOf = (entry: unknown) => (entry as { component?: Component }).component
</script>

<template>
  <template v-for="entry in entries" :key="entry.id">
    <component :is="componentOf(entry)" v-if="componentOf(entry)" v-bind="$attrs" />
  </template>
</template>
