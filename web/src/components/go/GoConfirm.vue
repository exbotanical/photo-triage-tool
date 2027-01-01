<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import type { Summary } from '../../api/types'

defineProps<{ summary: Summary }>()
const emit = defineEmits<{ confirm: []; cancel: [] }>()
</script>

<template>
  <section
    class="confirm"
    role="alertdialog"
    aria-labelledby="go-confirm-text"
    data-test="go-confirm"
  >
    <p id="go-confirm-text" data-test="go-confirm-text">
      Go files {{ summary.assets }} {{ summary.assets === 1 ? 'asset' : 'assets' }}:
      {{ summary.keep }} kept and {{ summary.quarantine }} quarantined.
    </p>
    <button
      type="button"
      class="primary"
      data-test="go-confirm-yes"
      @click="emit('confirm')"
    >
      Go
    </button>
    <button type="button" data-test="go-confirm-no" @click="emit('cancel')">
      Cancel
    </button>
  </section>
</template>

<style scoped>
.confirm {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
  align-items: center;
  margin-bottom: 1rem;
  padding: 0.75rem 1rem;
  border: 1px solid var(--accent);
  border-radius: var(--radius);
  background: var(--surface);
}

.confirm p {
  margin: 0 auto 0 0;
}
</style>
