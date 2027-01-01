<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { thumbUrl } from '../../api/client'

import type { Asset } from '../../api/types'

defineProps<{ asset: Asset; selected: boolean }>()
const emit = defineEmits<{ select: [id: number] }>()
</script>

<template>
  <button
    type="button"
    class="thumb"
    :class="{ quarantined: asset.decision === 'quarantine' }"
    :aria-pressed="selected"
    :aria-label="`Asset ${asset.id}`"
    :data-test="`thumb-${asset.id}`"
    @click="emit('select', asset.id)"
  >
    <img :src="thumbUrl(asset.id)" alt="" loading="lazy" />
    <span v-if="asset.kind !== 'photo'" class="badge kind">{{ asset.kind }}</span>
    <span
      v-if="asset.decision === 'quarantine'"
      class="badge marker"
      data-test="quarantined"
    >
      Quarantine
    </span>
  </button>
</template>

<style scoped>
.thumb {
  position: relative;
  display: block;
  width: 100%;
  aspect-ratio: 1;
  padding: 0;
  overflow: hidden;
  border: 2px solid transparent;
  background: var(--surface-2);
}

.thumb[aria-pressed='true'] {
  border-color: var(--accent);
}

.thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.quarantined img {
  opacity: 0.35;
  filter: grayscale(1);
}

.badge {
  position: absolute;
  padding: 0 0.35rem;
  border-radius: 4px;
  font-size: 0.7rem;
  color: var(--accent-text);
}

.kind {
  top: 0.25rem;
  left: 0.25rem;
  background: var(--accent);
}

.marker {
  right: 0.25rem;
  bottom: 0.25rem;
  background: var(--quarantine);
}
</style>
