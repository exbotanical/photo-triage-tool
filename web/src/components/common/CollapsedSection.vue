<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
defineProps<{ label: string; count: number }>()
const open = defineModel<boolean>('open', { default: false })
</script>

<template>
  <section class="collapsed">
    <button
      type="button"
      class="toggle"
      data-test="show-reviewed"
      :aria-expanded="open"
      @click="open = !open"
    >
      {{ open ? 'Hide' : 'Show' }} {{ label }} ({{ count }})
    </button>
    <div v-if="open" class="body" data-test="reviewed">
      <slot />
    </div>
  </section>
</template>

<style scoped>
.collapsed {
  margin-top: 1.5rem;
}

.body {
  display: grid;
  gap: 1rem;
  margin-top: 1rem;
}
</style>
