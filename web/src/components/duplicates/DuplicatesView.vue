<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

import { assetsOf, partitionGroups } from '../../lib/review/select'
import CollapsedSection from '../common/CollapsedSection.vue'

import GroupStrip from './GroupStrip.vue'

import type { Decision, Group, Review } from '../../api/types'

const props = defineProps<{ review: Review; selectedAssetId: null | number }>()
const emit = defineEmits<{
  decide: [assetId: number, decision: Decision]
  accept: [groupId: number]
  select: [assetId: number]
}>()

const groups = computed(() => partitionGroups(props.review))
const reviewedOpen = ref(false)
const navigable = computed(() => [
  ...groups.value.unreviewed,
  ...(reviewedOpen.value ? groups.value.reviewed : []),
])
const focusIndex = ref(0)
const focusMember = ref(0)
const focusedGroup = computed(() => {
  const count = navigable.value.length
  return count === 0 ? undefined : navigable.value[Math.min(focusIndex.value, count - 1)]
})
const elements = new Map<number, HTMLElement>()

function bind(group: Group, element: unknown): void {
  if (element instanceof HTMLElement) {
    elements.set(group.id, element)
  } else {
    elements.delete(group.id)
  }
}

function focusGroup(group: Group | undefined): void {
  if (group !== undefined) {
    elements.get(group.id)?.focus()
  }
}

function move(delta: number): void {
  const count = navigable.value.length
  const current = Math.min(focusIndex.value, count - 1)
  focusIndex.value = Math.max(0, Math.min(count - 1, current + delta))
  focusMember.value = 0
  focusGroup(focusedGroup.value)
}

function pick(group: Group, assetId: number, member: number): void {
  focusIndex.value = Math.max(0, navigable.value.indexOf(group))
  focusMember.value = member
  emit('select', assetId)
  focusGroup(group)
}

function toggleFocused(): void {
  const group = focusedGroup.value
  const asset =
    group === undefined
      ? undefined
      : assetsOf(props.review, group.asset_ids)[focusMember.value]
  if (asset !== undefined) {
    emit('decide', asset.id, asset.decision === 'keep' ? 'quarantine' : 'keep')
  }
}

function acceptFocused(): void {
  if (focusedGroup.value !== undefined) {
    emit('accept', focusedGroup.value.id)
  }
}

function handles(event: KeyboardEvent): boolean {
  const target = event.target
  const typing =
    target instanceof HTMLElement &&
    (target.isContentEditable || target.closest('input, textarea, select') !== null)
  const pressing =
    event.key === ' ' &&
    target instanceof HTMLElement &&
    target.closest('button, a, summary') !== null
  return !event.altKey && !event.ctrlKey && !event.metaKey && !typing && !pressing
}

function onKey(event: KeyboardEvent): void {
  if (!handles(event)) {
    return
  }
  const actions: Partial<Record<string, () => void>> = {
    'j': () => move(1),
    'k': () => move(-1),
    ' ': toggleFocused,
    'a': acceptFocused,
  }
  const action = actions[event.key]
  if (action !== undefined) {
    event.preventDefault()
    action()
  }
}

// The view takes focus from the tab that opened it, so the first space toggles a member.
onMounted(() => {
  globalThis.addEventListener('keydown', onKey)
  focusGroup(focusedGroup.value)
})
onBeforeUnmount(() => globalThis.removeEventListener('keydown', onKey))
</script>

<template>
  <div class="duplicates" data-test="duplicates">
    <p class="muted keys">
      <kbd>j</kbd> and <kbd>k</kbd> move between groups, <kbd>space</kbd> toggles the
      outlined member, and <kbd>a</kbd> accepts the group.
    </p>
    <p v-if="review.groups.length === 0" class="muted" data-test="no-groups">
      The scan found no duplicate groups.
    </p>
    <div class="list">
      <div
        v-for="group in groups.unreviewed"
        :key="group.id"
        :ref="element => bind(group, element)"
        tabindex="-1"
        class="slot"
      >
        <GroupStrip
          :group="group"
          :members="assetsOf(review, group.asset_ids)"
          :focused="group === focusedGroup"
          :focused-member="focusMember"
          :selected-asset-id="selectedAssetId"
          @decide="(id, decision) => emit('decide', id, decision)"
          @accept="emit('accept', group.id)"
          @select="(id, member) => pick(group, id, member)"
        />
      </div>
    </div>
    <CollapsedSection
      v-if="groups.reviewed.length > 0"
      v-model:open="reviewedOpen"
      label="reviewed groups"
      :count="groups.reviewed.length"
    >
      <div
        v-for="group in groups.reviewed"
        :key="group.id"
        :ref="element => bind(group, element)"
        tabindex="-1"
        class="slot"
      >
        <GroupStrip
          :group="group"
          :members="assetsOf(review, group.asset_ids)"
          :focused="group === focusedGroup"
          :focused-member="focusMember"
          :selected-asset-id="selectedAssetId"
          @decide="(id, decision) => emit('decide', id, decision)"
          @accept="emit('accept', group.id)"
          @select="(id, member) => pick(group, id, member)"
        />
      </div>
    </CollapsedSection>
  </div>
</template>

<style scoped>
.keys {
  margin: 0 0 1rem;
  font-size: 0.85rem;
}

kbd {
  padding: 0 0.3rem;
  border: 1px solid var(--line);
  border-radius: 4px;
  font-family: var(--font-mono);
  font-size: 0.8rem;
}

.list {
  display: grid;
  gap: 1rem;
}

.slot:focus {
  outline: none;
}
</style>
