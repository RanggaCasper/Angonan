import { onTauri, reportError } from '#layers/core'
import { defineStore } from 'pinia'
import { computed, effectScope, ref, shallowRef } from 'vue'
import { commands, events, type DeviceTag, type Group, type GroupsSnapshot } from '../generated/groups'

export const useGroupsStore = defineStore('groups', () => {
  const groups = shallowRef<Group[]>([])
  const tags = shallowRef<ReadonlyMap<string, DeviceTag>>(new Map())
  /** Group shown in the grid; null shows everything. */
  const activeId = ref<number | null>(null)
  let rev = -1
  let started = false

  const active = computed(() => groups.value.find((g) => g.id === activeId.value) ?? null)
  const activeMembers = computed(() => (active.value ? new Set(active.value.members) : null))

  function accept(s: GroupsSnapshot): void {
    if (s.rev < rev) return
    rev = s.rev
    groups.value = s.groups
    tags.value = new Map(s.tags.map((x) => [x.id, x]))
    if (activeId.value !== null && !s.groups.some((g) => g.id === activeId.value)) activeId.value = null
  }

  async function run(action: () => Promise<GroupsSnapshot>): Promise<boolean> {
    try {
      accept(await action())
      return true
    } catch (e) {
      reportError(e)
      return false
    }
  }

  async function start(): Promise<void> {
    if (started) return
    started = true
    try {
      await effectScope(true).run(() =>
        onTauri(events.groupsUpdated, (e) => {
          if (e.rev > rev) void run(() => commands.snapshot())
        }),
      )
    } catch (e) {
      started = false
      reportError(e)
      return
    }
    await run(() => commands.snapshot())
  }

  return {
    active, activeId, activeMembers, groups, tags,
    start,
    aliasOf: (id: string): string | undefined => tags.value.get(id)?.alias ?? undefined,
    labelsOf: (id: string): string[] => tags.value.get(id)?.labels ?? [],
    create: (name: string) => run(() => commands.create(name)),
    rename: (id: number, name: string) => run(() => commands.rename(id, name)),
    remove: (id: number) => run(() => commands.remove(id)),
    assign: (id: number, devices: string[]) => run(() => commands.assign(id, devices)),
    unassign: (id: number, devices: string[]) => run(() => commands.unassign(id, devices)),
    setAlias: (id: string, alias: string) => run(() => commands.setAlias(id, alias)),
    setLabels: (id: string, labels: string[]) => run(() => commands.setLabels(id, labels)),
    /** Moves a group one place up (-1) or down (1). */
    move: (id: number, by: -1 | 1) => {
      const ids = groups.value.map((g) => g.id)
      const from = ids.indexOf(id)
      const to = from + by
      if (from < 0 || to < 0 || to >= ids.length) return Promise.resolve(false)
      ;[ids[from], ids[to]] = [ids[to]!, ids[from]!]
      return run(() => commands.reorder(ids))
    },
  }
})
