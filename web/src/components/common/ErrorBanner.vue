<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
defineProps<{ message: null | string }>()
const emit = defineEmits<{ dismiss: [] }>()
</script>

<template>
  <div role="alert" class="banner-region">
    <p v-if="message !== null" class="banner" data-test="error-banner">
      <span><strong>Request failed.</strong> {{ message }}</span>
      <button type="button" data-test="dismiss-error" @click="emit('dismiss')">
        Dismiss
      </button>
    </p>
  </div>
</template>

<style scoped>
.banner {
  display: flex;
  gap: 1rem;
  align-items: center;
  justify-content: space-between;
  margin: 0 0 1rem;
  padding: 0.6rem 1rem;
  border-radius: var(--radius);
  color: var(--banner-text);
  background: var(--banner-bg);
}
</style>
