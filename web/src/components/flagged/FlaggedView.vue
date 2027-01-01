<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { computed } from 'vue'

import { partitionFlagged } from '../../lib/review/select'
import CollapsedSection from '../common/CollapsedSection.vue'

import FlaggedCard from './FlaggedCard.vue'

import type { Decision, Review } from '../../api/types'

const props = defineProps<{ review: Review; selectedAssetId: null | number }>()
const emit = defineEmits<{
  decide: [assetId: number, decision: Decision]
  select: [assetId: number]
}>()

const flagged = computed(() => partitionFlagged(props.review))
</script>

<template>
  <div class="flagged-view" data-test="flagged">
    <p v-if="flagged.unreviewed.length === 0" class="muted" data-test="no-flagged">
      No flagged asset is waiting for review.
    </p>
    <ul class="grid">
      <FlaggedCard
        v-for="asset in flagged.unreviewed"
        :key="asset.id"
        :asset="asset"
        :selected="asset.id === selectedAssetId"
        @decide="decision => emit('decide', asset.id, decision)"
        @select="emit('select', asset.id)"
      />
    </ul>
    <CollapsedSection
      v-if="flagged.reviewed.length > 0"
      label="reviewed flagged assets"
      :count="flagged.reviewed.length"
    >
      <ul class="grid">
        <FlaggedCard
          v-for="asset in flagged.reviewed"
          :key="asset.id"
          :asset="asset"
          :selected="asset.id === selectedAssetId"
          @decide="decision => emit('decide', asset.id, decision)"
          @select="emit('select', asset.id)"
        />
      </ul>
    </CollapsedSection>
  </div>
</template>

<style scoped>
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(10rem, 1fr));
  gap: 1rem;
  margin: 0;
  padding: 0;
  list-style: none;
}
</style>
