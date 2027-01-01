<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { ref, watch } from 'vue'

import { formatRange } from '../../lib/format/dates'
import AssetThumb from '../common/AssetThumb.vue'
import TagChips from '../common/TagChips.vue'

import type { Asset, Folder } from '../../api/types'
import type { Neighbours } from '../../lib/folders/neighbours'

const props = defineProps<{
  folder: Folder
  assets: Asset[]
  neighbours: Neighbours
  selectedAssetId: null | number
  daySelected: boolean
}>()
const emit = defineEmits<{
  select: [assetId: number]
  rename: [name: string]
  tags: [tags: string[]]
  merge: [into: number]
  remove: []
  toggleDay: []
}>()

const name = ref(props.folder.name)
watch(
  () => props.folder.name,
  next => {
    name.value = next
  },
)

function rename(): void {
  const next = name.value.trim()
  if (next !== props.folder.name) {
    emit('rename', next)
  }
}
</script>

<template>
  <section class="folder" :data-test="`folder-${folder.key}`">
    <header class="head">
      <div class="title">
        <input
          v-if="folder.kind === 'event'"
          v-model="name"
          type="text"
          class="name"
          aria-label="Event name"
          data-test="event-name"
          :placeholder="folder.proposed_name"
          @change="rename"
        />
        <label v-else-if="folder.kind === 'day'" class="select-day">
          <input
            type="checkbox"
            data-test="select-day"
            :checked="daySelected"
            @change="emit('toggleDay')"
          />
          <span class="visually-hidden">Select {{ folder.start }} for a new event</span>
        </label>
        <h3 data-test="range">{{ formatRange(folder.start, folder.end) }}</h3>
        <span v-if="folder.place !== null" class="muted" data-test="place">
          {{ folder.place }}
        </span>
        <span class="muted" data-test="count">
          {{ folder.asset_ids.length }}
          {{ folder.asset_ids.length === 1 ? 'asset' : 'assets' }}
        </span>
      </div>
      <div v-if="folder.kind === 'event'" class="actions">
        <button
          v-if="neighbours.previous !== null"
          type="button"
          data-test="merge-previous"
          @click="emit('merge', neighbours.previous)"
        >
          Merge into previous event
        </button>
        <button
          v-if="neighbours.next !== null"
          type="button"
          data-test="merge-next"
          @click="emit('merge', neighbours.next)"
        >
          Merge into next event
        </button>
        <button type="button" data-test="remove-event" @click="emit('remove')">
          Remove event
        </button>
      </div>
    </header>
    <p class="path mono muted" data-test="path">{{ folder.path }}</p>
    <TagChips
      v-if="folder.kind === 'event'"
      class="tags"
      label="Event tags"
      :tags="folder.tags"
      @change="tags => emit('tags', tags)"
    />
    <ul class="grid">
      <li v-for="asset in assets" :key="asset.id">
        <AssetThumb
          :asset="asset"
          :selected="asset.id === selectedAssetId"
          @select="id => emit('select', id)"
        />
      </li>
    </ul>
  </section>
</template>

<style scoped>
.folder {
  padding: 1rem;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
}

.head {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem 1rem;
  align-items: center;
  justify-content: space-between;
}

.title {
  display: flex;
  flex-wrap: wrap;
  gap: 0.25rem 0.75rem;
  align-items: baseline;
}

.name {
  font-weight: 600;
}

h3 {
  margin: 0;
  font-size: 1rem;
  font-weight: 600;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
}

.path {
  margin: 0.25rem 0 0.5rem;
}

.tags {
  margin-bottom: 0.75rem;
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(7.5rem, 1fr));
  gap: 0.4rem;
  margin: 0;
  padding: 0;
  list-style: none;
}
</style>
