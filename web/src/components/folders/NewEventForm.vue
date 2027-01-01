<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { ref } from 'vue'

import type { DayRun } from '../../lib/folders/run'

const props = defineProps<{ run: DayRun | null }>()
const emit = defineEmits<{ create: [name: string]; clear: [] }>()

const name = ref('')

function create(): void {
  const next = name.value.trim()
  if (props.run !== null && next !== '') {
    emit('create', next)
    name.value = ''
  }
}
</script>

<template>
  <form class="new-event" data-test="new-event" @submit.prevent="create">
    <template v-if="run !== null">
      <span>
        New event from <strong data-test="new-start">{{ run.start }}</strong> to
        <strong data-test="new-end">{{ run.end }}</strong>
      </span>
      <input
        v-model="name"
        type="text"
        aria-label="New event name"
        placeholder="Event name"
        data-test="new-name"
      />
      <button
        type="submit"
        class="primary"
        data-test="create-event"
        :disabled="name.trim() === ''"
      >
        Create event
      </button>
    </template>
    <span v-else data-test="not-adjacent"
      >Select days that are adjacent in the list.</span
    >
    <button type="button" data-test="clear-days" @click="emit('clear')">
      Clear selection
    </button>
  </form>
</template>

<style scoped>
.new-event {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
  align-items: center;
  margin-bottom: 1rem;
  padding: 0.6rem 1rem;
  border: 1px solid var(--accent);
  border-radius: var(--radius);
  background: var(--surface);
  box-shadow: 0 2px 8px var(--shadow);
}
</style>
