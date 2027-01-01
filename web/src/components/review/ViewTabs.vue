<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import type { View } from '../../lib/review/view'

defineProps<{ groups: number; flagged: number }>()
const view = defineModel<View>({ required: true })
</script>

<template>
  <nav class="tabs" role="tablist" aria-label="Views">
    <button
      type="button"
      role="tab"
      data-test="tab-folders"
      :aria-selected="view === 'folders'"
      @click="view = 'folders'"
    >
      Folders
    </button>
    <button
      type="button"
      role="tab"
      data-test="tab-duplicates"
      :aria-selected="view === 'duplicates'"
      @click="view = 'duplicates'"
    >
      Duplicates <span class="count">{{ groups }}</span>
    </button>
    <button
      type="button"
      role="tab"
      data-test="tab-flagged"
      :aria-selected="view === 'flagged'"
      @click="view = 'flagged'"
    >
      Flagged <span class="count">{{ flagged }}</span>
    </button>
  </nav>
</template>

<style scoped>
.tabs {
  display: flex;
  gap: 0.25rem;
  margin-bottom: 1rem;
  border-bottom: 1px solid var(--line);
}

.tabs button {
  border: 0;
  border-bottom: 2px solid transparent;
  border-radius: 0;
  background: transparent;
}

.tabs button[aria-selected='true'] {
  border-bottom-color: var(--accent);
  font-weight: 600;
}

.count {
  padding: 0 0.4rem;
  border-radius: 999px;
  font-size: 0.75rem;
  background: var(--surface-2);
}
</style>
