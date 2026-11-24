<script setup lang="ts">
import { useT } from '#layers/core'
import { UiButton, UiField } from '#layers/ui'
import { computed, ref } from 'vue'
import { parseLabels } from '../src/labels'
import { useGroupsStore } from '../stores/groups'

const props = defineProps<{ id: string }>()
const t = useT('groups')
const groups = useGroupsStore()
const alias = ref(groups.aliasOf(props.id) ?? '')
const labels = ref(groups.labelsOf(props.id).join(', '))
const dirty = computed(
  () => alias.value.trim() !== (groups.aliasOf(props.id) ?? '') || parseLabels(labels.value).join() !== groups.labelsOf(props.id).join(),
)

async function save(): Promise<void> {
  await groups.setAlias(props.id, alias.value)
  if (await groups.setLabels(props.id, parseLabels(labels.value))) labels.value = groups.labelsOf(props.id).join(', ')
}

function toggle(groupId: number, member: boolean): void {
  void (member ? groups.unassign(groupId, [props.id]) : groups.assign(groupId, [props.id]))
}
</script>

<template>
  <div class="tags">
    <UiField v-slot="{ id: field }" :label="t('alias')">
      <input :id="field" v-model="alias" maxlength="60" @keydown.enter="save" />
    </UiField>
    <UiField v-slot="{ id: field }" :label="t('labels')" :hint="t('labelsHint')">
      <input :id="field" v-model="labels" @keydown.enter="save" />
    </UiField>
    <UiButton :disabled="!dirty" @click="save">{{ t('save') }}</UiButton>
    <fieldset v-if="groups.groups.length">
      <legend>{{ t('title') }}</legend>
      <label v-for="g in groups.groups" :key="g.id">
        <input type="checkbox" :checked="g.members.includes(id)" @change="toggle(g.id, g.members.includes(id))" />
        {{ g.name }}
      </label>
    </fieldset>
  </div>
</template>

<style scoped>
.tags {
  display: grid;
  gap: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--line);
}
fieldset {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 16px;
  margin: 0;
  padding: 8px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
}
legend {
  padding: 0 4px;
  font-size: 13px;
}
label {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
input[type='checkbox'] {
  accent-color: var(--lime);
}
</style>
