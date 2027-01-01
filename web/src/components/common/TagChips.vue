<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { ref } from 'vue'

const props = defineProps<{ tags: readonly string[]; label: string }>()
const emit = defineEmits<{ change: [tags: string[]] }>()

const draft = ref('')

function add(): void {
  const tag = draft.value.trim()
  draft.value = ''
  if (tag !== '' && !props.tags.includes(tag)) {
    emit('change', [...props.tags, tag])
  }
}

function remove(tag: string): void {
  emit(
    'change',
    props.tags.filter(other => other !== tag),
  )
}
</script>

<template>
  <ul class="chips" :aria-label="label" data-test="tag-chips">
    <li v-for="tag in tags" :key="tag" class="chip" data-test="tag">
      <span>{{ tag }}</span>
      <button
        type="button"
        class="remove"
        :aria-label="`Remove tag ${tag}`"
        data-test="remove-tag"
        @click="remove(tag)"
      >
        ×
      </button>
    </li>
    <li class="add">
      <input
        v-model="draft"
        type="text"
        placeholder="Add tag"
        :aria-label="`Add to ${label}`"
        data-test="add-tag"
        @keydown.enter.prevent="add"
      />
    </li>
  </ul>
</template>

<style scoped>
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem;
  align-items: center;
  margin: 0;
  padding: 0;
  list-style: none;
}

.chip {
  display: inline-flex;
  gap: 0.2rem;
  align-items: center;
  padding: 0.05rem 0.2rem 0.05rem 0.55rem;
  border-radius: 999px;
  font-size: 0.85rem;
  background: var(--surface-2);
}

.remove {
  padding: 0 0.35rem;
  border: 0;
  border-radius: 999px;
  background: transparent;
}

.add input {
  width: 8rem;
  padding: 0.1rem 0.4rem;
  font-size: 0.85rem;
}
</style>
