<script setup lang="ts">
import { useT } from '#layers/core'
import { DEVICE_DRAG_TYPE, readDraggedDevices, useDevicesStore } from '#layers/devices'
import { UiButton, UiDialog, UiField } from '#layers/ui'
import { nextTick, ref } from 'vue'
import type { Group } from '../generated/groups'
import { useGroupsStore } from '../stores/groups'

const t = useT('groups')
const groups = useGroupsStore()
const devices = useDevicesStore()
const name = ref('')
const over = ref<number | null>(null)
const editing = ref<Group | null>(null)
const editName = ref('')
const confirmRemove = ref(false)

async function create(): Promise<void> {
  if (name.value.trim() && (await groups.create(name.value))) name.value = ''
}

function dragover(event: DragEvent, id: number): void {
  if (!event.dataTransfer?.types.includes(DEVICE_DRAG_TYPE)) return
  event.preventDefault()
  event.dataTransfer.dropEffect = 'copy'
  over.value = id
}

function drop(event: DragEvent, id: number): void {
  over.value = null
  const ids = readDraggedDevices(event)
  if (ids?.length) void groups.assign(id, ids)
}

function onlineIn(group: Group): number {
  return group.members.filter((m) => devices.byId.get(m)?.state === 'online').length
}

function selectGroup(group: Group): void {
  groups.activeId = group.id
  // The grid filter changes first, so the selection matches what is shown.
  void nextTick(() => devices.select(group.members.filter((m) => devices.byId.get(m)?.state === 'online')))
}

function edit(group: Group): void {
  editing.value = group
  editName.value = group.name
  confirmRemove.value = false
}

async function saveEdit(): Promise<void> {
  if (editing.value && (await groups.rename(editing.value.id, editName.value))) editing.value = null
}

async function removeEdit(): Promise<void> {
  if (!confirmRemove.value) confirmRemove.value = true
  else if (editing.value && (await groups.remove(editing.value.id))) editing.value = null
}
</script>

<template>
  <div class="panel">
    <h2>{{ t('title') }}</h2>
    <ul>
      <li>
        <button type="button" class="item" :class="{ on: groups.activeId === null }" @click="groups.activeId = null">
          <span class="name">{{ t('all') }}</span>
          <span class="num muted">{{ devices.all.length }}</span>
        </button>
      </li>
      <li
        v-for="g in groups.groups"
        :key="g.id"
        :class="{ over: over === g.id }"
        @dragover="dragover($event, g.id)"
        @dragleave="over = null"
        @drop.prevent="drop($event, g.id)"
      >
        <button type="button" class="item" :class="{ on: groups.activeId === g.id }" @click="groups.activeId = g.id" @dblclick="selectGroup(g)">
          <span class="name" :title="g.name">{{ g.name }}</span>
          <span class="num muted">{{ onlineIn(g) }}/{{ g.members.length }}</span>
        </button>
        <span class="tools">
          <button type="button" :title="t('select')" :aria-label="t('selectNamed', { name: g.name })" @click="selectGroup(g)">✓</button>
          <button type="button" :title="t('edit')" :aria-label="t('editNamed', { name: g.name })" @click="edit(g)">✎</button>
        </span>
      </li>
    </ul>
    <p v-if="!groups.groups.length" class="muted hint">{{ t('empty') }}</p>
    <form @submit.prevent="create">
      <input v-model="name" maxlength="60" :placeholder="t('newName')" :aria-label="t('newName')" />
      <UiButton size="s" :disabled="!name.trim()" @click="create">{{ t('add') }}</UiButton>
    </form>
    <UiButton
      v-if="groups.active && devices.selection.length"
      size="s"
      @click="groups.unassign(groups.active.id, devices.selection)"
    >
      {{ t('removeSelected', { n: devices.selection.length }) }}
    </UiButton>

    <UiDialog v-if="editing" :title="t('editTitle')" :close-label="t('close')" width="420px" @close="editing = null">
      <UiField v-slot="{ id }" :label="t('name')">
        <input :id="id" v-model="editName" maxlength="60" @keydown.enter="saveEdit" />
      </UiField>
      <div class="row">
        <UiButton size="s" @click="groups.move(editing.id, -1)">{{ t('up') }}</UiButton>
        <UiButton size="s" @click="groups.move(editing.id, 1)">{{ t('down') }}</UiButton>
      </div>
      <template #actions>
        <UiButton variant="danger" @click="removeEdit">{{ confirmRemove ? t('removeConfirm') : t('remove') }}</UiButton>
        <UiButton variant="solid" :disabled="!editName.trim()" @click="saveEdit">{{ t('save') }}</UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.panel {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
  padding: 12px 10px;
}
h2 {
  padding: 0 6px;
  font-size: 14px;
}
ul {
  display: grid;
  gap: 2px;
  margin: 0;
  padding: 0;
  list-style: none;
}
li {
  position: relative;
  display: flex;
  align-items: center;
  border-radius: 6px;
}
.over {
  outline: 2px dashed var(--teal);
  outline-offset: -2px;
}
.item {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-width: 0;
  min-height: 34px;
  padding: 0 8px;
  border: 0;
  border-radius: 6px;
  background: none;
  text-align: left;
  cursor: pointer;
}
.item:hover {
  background: var(--panel-2);
}
.on {
  background: var(--console);
  box-shadow: inset 3px 0 0 var(--teal);
}
.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tools {
  display: flex;
  flex: none;
}
.tools button {
  width: 26px;
  height: 28px;
  border: 0;
  border-radius: 6px;
  background: none;
  color: var(--text-2);
  cursor: pointer;
}
.tools button:hover {
  background: var(--panel-2);
  color: var(--text);
}
.hint {
  margin: 0;
  padding: 0 6px;
  font-size: 12px;
}
form {
  display: flex;
  gap: 6px;
}
form input {
  flex: 1;
  width: 0;
  min-width: 0;
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
}
.row {
  display: flex;
  gap: 8px;
}
</style>
