<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import type { Decision } from '../../api/types'

const props = defineProps<{ decision: Decision; label: string }>()
const emit = defineEmits<{ change: [decision: Decision] }>()

function choose(decision: Decision): void {
  if (decision !== props.decision) {
    emit('change', decision)
  }
}

const OPTIONS: { decision: Decision; text: string }[] = [
  { decision: 'keep', text: 'Keep' },
  { decision: 'quarantine', text: 'Quarantine' },
]
</script>

<template>
  <div class="toggle" role="group" :aria-label="label" data-test="decision">
    <button
      v-for="option in OPTIONS"
      :key="option.decision"
      type="button"
      :class="option.decision"
      :aria-pressed="decision === option.decision"
      :data-test="`decide-${option.decision}`"
      @click="choose(option.decision)"
    >
      {{ option.text }}
    </button>
  </div>
</template>

<style scoped>
.toggle {
  display: inline-flex;
}

.toggle button {
  padding: 0.15rem 0.55rem;
  font-size: 0.8rem;
}

.toggle button:first-child {
  border-radius: var(--radius) 0 0 var(--radius);
}

.toggle button:last-child {
  border-left: 0;
  border-radius: 0 var(--radius) var(--radius) 0;
}

.toggle .keep[aria-pressed='true'] {
  color: var(--accent-text);
  background: var(--keeper);
}

.toggle .quarantine[aria-pressed='true'] {
  color: var(--accent-text);
  background: var(--quarantine);
}
</style>
