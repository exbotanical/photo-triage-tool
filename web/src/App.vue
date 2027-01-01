<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import AssetPanel from './components/asset/AssetPanel.vue'
import ErrorBanner from './components/common/ErrorBanner.vue'
import DuplicatesView from './components/duplicates/DuplicatesView.vue'
import FlaggedView from './components/flagged/FlaggedView.vue'
import FolderList from './components/folders/FolderList.vue'
import GoConfirm from './components/go/GoConfirm.vue'
import GoPanel from './components/go/GoPanel.vue'
import AppHeader from './components/header/AppHeader.vue'
import EmptyInbox from './components/review/EmptyInbox.vue'
import ViewTabs from './components/review/ViewTabs.vue'
import { useErrorReport } from './lib/errors/useErrorReport'
import { useGo } from './lib/go/useGo'
import { assetOf } from './lib/review/select'
import { useReview } from './lib/review/useReview'

import type { Fetch } from './api/client'
import type { View } from './lib/review/view'

const props = defineProps<{
  fetcher: Fetch
  clipboard: Pick<Clipboard, 'writeText'>
}>()

const { error, report, dismiss } = useErrorReport()
const state = useReview(props.fetcher, report)
const go = useGo(props.fetcher, report, () => void state.load())
const review = state.review

const view = ref<View>('folders')
const selectedId = ref<null | number>(null)
const confirming = ref(false)
const copied = ref(false)

const selectedAsset = computed(() =>
  review.value === null || selectedId.value === null
    ? undefined
    : assetOf(review.value, selectedId.value),
)
const goStatus = computed(() => go.status.value ?? review.value?.go ?? null)

watch(
  () => review.value?.go,
  status => {
    if (status !== undefined) {
      go.track(status)
    }
  },
)

async function startGo(): Promise<void> {
  confirming.value = false
  copied.value = false
  await go.start()
}

async function copyUploadDir(): Promise<void> {
  const dir = goStatus.value?.result?.upload_dir
  if (dir === null || dir === undefined) {
    return
  }
  try {
    await props.clipboard.writeText(dir)
    copied.value = true
  } catch (error_) {
    report(error_)
  }
}

void state.load()
</script>

<template>
  <AppHeader
    v-if="review !== null"
    :summary="review.summary"
    :go-state="goStatus?.state ?? 'idle'"
    @go="confirming = true"
  />
  <main class="page">
    <ErrorBanner :message="error" @dismiss="dismiss" />
    <GoConfirm
      v-if="confirming && review !== null"
      :summary="review.summary"
      @confirm="startGo"
      @cancel="confirming = false"
    />
    <p v-if="review === null && error === null" class="muted">Loading the review…</p>
    <template v-if="review !== null && goStatus !== null">
      <GoPanel
        v-if="goStatus.state !== 'idle'"
        :status="goStatus"
        :copied="copied"
        @copy="copyUploadDir"
        @uploaded="go.markUploaded"
      />
      <EmptyInbox v-if="review.summary.assets === 0 && goStatus.state === 'idle'" />
      <div
        v-else-if="review.summary.assets > 0 && goStatus.state !== 'running'"
        class="layout"
        :class="{ 'with-panel': selectedAsset !== undefined }"
      >
        <div class="views">
          <ViewTabs
            v-model="view"
            :groups="review.summary.groups_unreviewed"
            :flagged="review.summary.flagged_unreviewed"
          />
          <FolderList
            v-if="view === 'folders'"
            :review="review"
            :selected-asset-id="selectedId"
            @select="id => (selectedId = id)"
            @update-event="state.updateEvent"
            @merge-event="state.mergeEvent"
            @remove-event="state.removeEvent"
            @create-event="state.createEvent"
          />
          <DuplicatesView
            v-else-if="view === 'duplicates'"
            :review="review"
            :selected-asset-id="selectedId"
            @select="id => (selectedId = id)"
            @decide="state.decide"
            @accept="state.acceptGroup"
          />
          <FlaggedView
            v-else
            :review="review"
            :selected-asset-id="selectedId"
            @select="id => (selectedId = id)"
            @decide="state.decide"
          />
        </div>
        <AssetPanel
          v-if="selectedAsset !== undefined"
          :asset="selectedAsset"
          @close="selectedId = null"
          @decide="state.decide"
          @tags="state.setTags"
        />
      </div>
    </template>
  </main>
</template>

<style scoped>
.page {
  max-width: 100rem;
  margin: 0 auto;
  padding: 1.5rem;
}

.layout {
  display: grid;
  gap: 1.5rem;
  align-items: start;
}

.layout.with-panel {
  grid-template-columns: minmax(0, 1fr) minmax(20rem, 28rem);
}
</style>
