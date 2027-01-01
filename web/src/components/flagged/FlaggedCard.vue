<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { FLAG_LABELS } from '../../lib/assets/describe'
import { formatCapture } from '../../lib/format/dates'
import AssetThumb from '../common/AssetThumb.vue'
import DecisionToggle from '../common/DecisionToggle.vue'

import type { Asset, Decision } from '../../api/types'

defineProps<{ asset: Asset; selected: boolean }>()
const emit = defineEmits<{ decide: [decision: Decision]; select: [] }>()
</script>

<template>
  <li class="flagged" :data-test="`flagged-${asset.id}`">
    <AssetThumb :asset="asset" :selected="selected" @select="emit('select')" />
    <ul class="flags">
      <li v-for="flag in asset.flags" :key="flag" data-test="flag">
        {{ FLAG_LABELS[flag] }}
      </li>
    </ul>
    <span class="muted capture">{{ formatCapture(asset.capture) }}</span>
    <DecisionToggle
      :decision="asset.decision"
      :label="`Decision for asset ${asset.id}`"
      @change="decision => emit('decide', decision)"
    />
  </li>
</template>

<style scoped>
.flagged {
  display: grid;
  gap: 0.35rem;
  align-content: start;
}

.flags {
  display: flex;
  flex-wrap: wrap;
  gap: 0.25rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.flags li {
  padding: 0 0.45rem;
  border-radius: 999px;
  font-size: 0.75rem;
  color: var(--accent-text);
  background: var(--quarantine);
}

.capture {
  font-size: 0.8rem;
}
</style>
