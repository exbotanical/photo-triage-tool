<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { neighbourEvents } from '../../lib/folders/neighbours'
import { dayRun } from '../../lib/folders/run'
import { assetsOf } from '../../lib/review/select'

import FolderCard from './FolderCard.vue'
import NewEventForm from './NewEventForm.vue'

import type { EventBody, Folder, NewEventBody, Review } from '../../api/types'

const props = defineProps<{ review: Review; selectedAssetId: null | number }>()
const emit = defineEmits<{
  select: [assetId: number]
  updateEvent: [eventId: number, body: EventBody]
  mergeEvent: [eventId: number, into: number]
  removeEvent: [eventId: number]
  createEvent: [body: NewEventBody]
}>()

const selectedDays = ref<ReadonlySet<string>>(new Set())
const run = computed(() => dayRun(props.review.folders, selectedDays.value))

// A created event replaces its days, so the selection drops keys that no longer name a day.
watch(
  () => props.review.folders,
  folders => {
    const days = new Set(
      folders.filter(folder => folder.kind === 'day').map(folder => folder.key),
    )
    selectedDays.value = new Set([...selectedDays.value].filter(key => days.has(key)))
  },
)

function toggleDay(key: string): void {
  const next = new Set(selectedDays.value)
  if (!next.delete(key)) {
    next.add(key)
  }
  selectedDays.value = next
}

function create(name: string): void {
  if (run.value !== null) {
    emit('createEvent', { name, start: run.value.start, end: run.value.end })
  }
}

function withEvent(folder: Folder, action: (eventId: number) => void): void {
  if (folder.event_id !== null) {
    action(folder.event_id)
  }
}
</script>

<template>
  <div class="folders" data-test="folders">
    <NewEventForm
      v-if="selectedDays.size > 0"
      :run="run"
      @create="create"
      @clear="selectedDays = new Set()"
    />
    <FolderCard
      v-for="(folder, index) in review.folders"
      :key="folder.key"
      :folder="folder"
      :assets="assetsOf(review, folder.asset_ids)"
      :neighbours="neighbourEvents(review.folders, index)"
      :selected-asset-id="selectedAssetId"
      :day-selected="selectedDays.has(folder.key)"
      @select="id => emit('select', id)"
      @rename="
        name =>
          withEvent(folder, id => emit('updateEvent', id, { name, tags: folder.tags }))
      "
      @tags="
        tags =>
          withEvent(folder, id => emit('updateEvent', id, { name: folder.name, tags }))
      "
      @merge="into => withEvent(folder, id => emit('mergeEvent', id, into))"
      @remove="withEvent(folder, id => emit('removeEvent', id))"
      @toggle-day="toggleDay(folder.key)"
    />
  </div>
</template>

<style scoped>
.folders {
  display: grid;
  gap: 1rem;
}
</style>
