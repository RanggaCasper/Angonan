<script setup lang="ts">
import type { Component } from 'vue'
import type { AppSlots } from '../index'
import { contributionsOf } from '../src/contributions'

defineOptions({ inheritAttrs: false })
const props = defineProps<{ name: keyof AppSlots }>()
const entries = contributionsOf(props.name)
const componentOf = (entry: unknown) => (entry as { component?: Component }).component
</script>

<template>
  <template v-for="entry in entries" :key="entry.id">
    <component :is="componentOf(entry)" v-if="componentOf(entry)" v-bind="$attrs" />
  </template>
</template>
