<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { assetSize, dimensions } from '../../lib/assets/describe'
import { formatBytes } from '../../lib/format/bytes'
import AssetThumb from '../common/AssetThumb.vue'
import DecisionToggle from '../common/DecisionToggle.vue'

import type { Asset, Decision, Group } from '../../api/types'

defineProps<{
  group: Group
  members: Asset[]
  focused: boolean
  focusedMember: number
  selectedAssetId: null | number
}>()
const emit = defineEmits<{
  decide: [assetId: number, decision: Decision]
  accept: []
  select: [assetId: number, member: number]
}>()
</script>

<template>
  <article
    class="group"
    :class="{ focused }"
    :aria-label="`Group ${group.id}`"
    :data-test="`group-${group.id}`"
  >
    <header class="head">
      <h3>{{ group.kind === 'copy' ? 'Copies' : 'Near duplicates' }}</h3>
      <span v-if="group.reviewed" class="muted" data-test="group-reviewed">Reviewed</span>
      <button type="button" class="primary" data-test="accept" @click="emit('accept')">
        Accept
      </button>
    </header>
    <ol class="strip">
      <li
        v-for="(asset, index) in members"
        :key="asset.id"
        class="member"
        :class="{
          keeper: asset.id === group.keeper_id,
          current: focused && index === focusedMember,
        }"
        :data-test="`member-${asset.id}`"
      >
        <AssetThumb
          :asset="asset"
          :selected="asset.id === selectedAssetId"
          @select="id => emit('select', id, index)"
        />
        <span v-if="asset.id === group.keeper_id" class="keeper-label" data-test="keeper">
          Keeper
        </span>
        <span class="facts muted">
          <span data-test="dimensions">{{ dimensions(asset) ?? 'Unknown size' }}</span>
          <span data-test="size">{{ formatBytes(assetSize(asset)) }}</span>
        </span>
        <DecisionToggle
          :decision="asset.decision"
          :label="`Decision for asset ${asset.id}`"
          @change="decision => emit('decide', asset.id, decision)"
        />
      </li>
    </ol>
  </article>
</template>

<style scoped>
.group {
  padding: 1rem;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
}

.group.focused {
  border-color: var(--focus);
  box-shadow: 0 0 0 1px var(--focus);
}

.head {
  display: flex;
  gap: 1rem;
  align-items: center;
  margin-bottom: 0.75rem;
}

h3 {
  margin: 0;
  font-size: 1rem;
}

.head .primary {
  margin-left: auto;
}

.strip {
  display: flex;
  gap: 0.75rem;
  margin: 0;
  padding: 0 0 0.25rem;
  overflow-x: auto;
  list-style: none;
}

.member {
  display: grid;
  flex: 0 0 10rem;
  gap: 0.3rem;
  padding: 0.3rem;
  border: 2px solid transparent;
  border-radius: var(--radius);
}

.member.keeper {
  border-color: var(--keeper);
}

.member.current {
  outline: 2px dashed var(--focus);
  outline-offset: 2px;
}

.keeper-label {
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--keeper);
}

.facts {
  display: flex;
  justify-content: space-between;
  font-size: 0.8rem;
}
</style>
