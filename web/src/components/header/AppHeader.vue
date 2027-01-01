<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { computed, ref } from 'vue'

import { unreviewedCount } from '../../lib/review/select'

import type { GoState, Summary } from '../../api/types'

const props = defineProps<{ summary: Summary; goState: GoState }>()
const emit = defineEmits<{ go: [] }>()

const withUnreviewed = ref(false)

const unreviewed = computed(() => unreviewedCount(props.summary))
const canGo = computed(
  () =>
    props.goState !== 'running' &&
    props.summary.assets > 0 &&
    (unreviewed.value === 0 || withUnreviewed.value),
)

const counts = computed(() => [
  { key: 'assets', label: 'Assets', value: props.summary.assets },
  { key: 'keep', label: 'Keep', value: props.summary.keep },
  { key: 'quarantine', label: 'Quarantine', value: props.summary.quarantine },
  { key: 'exact', label: 'Exact duplicates', value: props.summary.exact_duplicates },
  { key: 'groups', label: 'Groups to review', value: props.summary.groups_unreviewed },
  { key: 'flagged', label: 'Flagged to review', value: props.summary.flagged_unreviewed },
  { key: 'undated', label: 'Undated', value: props.summary.undated },
])
</script>

<template>
  <header class="appbar">
    <h1>photo-triage-tool review</h1>
    <dl class="counts" data-test="summary">
      <div v-for="count in counts" :key="count.key">
        <dt>{{ count.label }}</dt>
        <dd :data-test="`count-${count.key}`">{{ count.value }}</dd>
      </div>
    </dl>
    <div class="go">
      <label v-if="unreviewed > 0" class="override">
        <input v-model="withUnreviewed" type="checkbox" data-test="go-unreviewed" />
        Go with unreviewed items
      </label>
      <button
        type="button"
        class="primary"
        data-test="go"
        :disabled="!canGo"
        @click="emit('go')"
      >
        Go
      </button>
    </div>
  </header>
</template>

<style scoped>
.appbar {
  display: flex;
  flex-wrap: wrap;
  gap: 1rem 2rem;
  align-items: center;
  justify-content: space-between;
  padding: 0.75rem 1.5rem;
  border-bottom: 1px solid var(--line);
  background: var(--surface);
}

h1 {
  margin: 0;
  font-size: 1.2rem;
  font-weight: 650;
}

.counts {
  display: flex;
  flex-wrap: wrap;
  gap: 0.25rem 1.25rem;
  margin: 0;
}

.counts div {
  display: flex;
  gap: 0.35rem;
  align-items: baseline;
}

dt {
  font-size: 0.8rem;
  color: var(--text-2);
}

dd {
  margin: 0;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.go {
  display: flex;
  gap: 1rem;
  align-items: center;
}

.override {
  display: inline-flex;
  gap: 0.35rem;
  align-items: center;
  font-size: 0.875rem;
}
</style>
