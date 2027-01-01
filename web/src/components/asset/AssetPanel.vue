<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { computed } from 'vue'

import { contentUrl, previewUrl } from '../../api/client'
import {
  dimensions,
  FLAG_LABELS,
  manualTags,
  playableFile,
} from '../../lib/assets/describe'
import { formatBytes } from '../../lib/format/bytes'
import { formatCapture } from '../../lib/format/dates'
import DecisionToggle from '../common/DecisionToggle.vue'
import TagChips from '../common/TagChips.vue'

import type { Asset, Decision } from '../../api/types'

const props = defineProps<{ asset: Asset }>()
const emit = defineEmits<{
  close: []
  decide: [assetId: number, decision: Decision]
  tags: [assetId: number, tags: string[]]
}>()

const video = computed(() => playableFile(props.asset))
const manual = computed(() => manualTags(props.asset))
const derived = computed(() => props.asset.tags.filter(tag => tag.source !== 'manual'))
</script>

<template>
  <aside class="panel" :aria-label="`Asset ${asset.id}`" data-test="asset-panel">
    <header class="head">
      <h2>Asset {{ asset.id }}</h2>
      <button type="button" data-test="close-panel" @click="emit('close')">Close</button>
    </header>
    <video
      v-if="video !== null"
      class="media"
      controls
      preload="metadata"
      data-test="video"
      :poster="previewUrl(asset.id)"
      :src="contentUrl(video.id)"
    />
    <img v-else class="media" alt="" data-test="preview" :src="previewUrl(asset.id)" />
    <DecisionToggle
      :decision="asset.decision"
      :label="`Decision for asset ${asset.id}`"
      @change="decision => emit('decide', asset.id, decision)"
    />
    <dl class="facts">
      <dt>Captured</dt>
      <dd data-test="capture">
        {{ formatCapture(asset.capture) }} ({{ asset.confidence }} confidence)
      </dd>
      <dt>Owner</dt>
      <dd data-test="owner">{{ asset.owner }}</dd>
      <dt>Place</dt>
      <dd data-test="place">{{ asset.place ?? 'Unknown' }}</dd>
      <dt>Kind</dt>
      <dd>
        {{ asset.kind
        }}<template v-if="dimensions(asset) !== null">, {{ dimensions(asset) }}</template>
      </dd>
      <dt>Folder</dt>
      <dd class="mono">{{ asset.folder }}</dd>
      <template v-if="asset.flags.length > 0">
        <dt>Flags</dt>
        <dd data-test="flags">
          {{ asset.flags.map(flag => FLAG_LABELS[flag]).join(', ') }}
        </dd>
      </template>
    </dl>
    <h3>Files</h3>
    <ul class="files">
      <li v-for="file in asset.files" :key="file.id" data-test="file">
        <a :href="contentUrl(file.id)" target="_blank" rel="noopener">{{ file.name }}</a>
        <span class="muted">{{ file.role }}, {{ formatBytes(file.size) }}</span>
      </li>
    </ul>
    <h3>Tags</h3>
    <TagChips
      label="Manual tags"
      :tags="manual"
      @change="tags => emit('tags', asset.id, tags)"
    />
    <ul v-if="derived.length > 0" class="derived" aria-label="Derived tags">
      <li
        v-for="tag in derived"
        :key="`${tag.source}:${tag.tag}`"
        data-test="derived-tag"
      >
        {{ tag.tag }}
        <span class="muted">{{ tag.source === 'ml' ? 'ML' : 'Google people' }}</span>
      </li>
    </ul>
  </aside>
</template>

<style scoped>
.panel {
  position: sticky;
  top: 1rem;
  display: grid;
  gap: 0.75rem;
  max-height: calc(100vh - 2rem);
  padding: 1rem;
  overflow-y: auto;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

h2,
h3 {
  margin: 0;
  font-size: 1rem;
}

.media {
  width: 100%;
  max-height: 60vh;
  object-fit: contain;
  background: var(--surface-2);
}

.facts {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 0.2rem 0.75rem;
  margin: 0;
}

dt {
  color: var(--text-2);
}

dd {
  margin: 0;
  overflow-wrap: anywhere;
}

.files,
.derived {
  display: grid;
  gap: 0.2rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.files li {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  overflow-wrap: anywhere;
}

.derived {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem;
}

.derived li {
  padding: 0.05rem 0.55rem;
  border-radius: 999px;
  font-size: 0.85rem;
  background: var(--surface-2);
}
</style>
