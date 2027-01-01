<!-- SPDX-License-Identifier: MIT -->
<!-- License-Overlay: NCTO-1.0 -->

<script setup lang="ts">
import { formatBytes } from '../../lib/format/bytes'

import type { GoStatus } from '../../api/types'

defineProps<{ status: GoStatus; copied: boolean }>()
const emit = defineEmits<{ copy: []; uploaded: [] }>()
</script>

<template>
  <section class="go-panel" data-test="go-panel" aria-live="polite">
    <template v-if="status.state === 'running'">
      <h2>Go is running</h2>
      <p data-test="go-step">{{ status.step }}</p>
      <progress
        :max="Math.max(status.total, 1)"
        :value="status.done"
        data-test="go-progress"
      />
      <p class="muted" data-test="go-count">{{ status.done }} / {{ status.total }}</p>
    </template>
    <template v-else-if="status.state === 'failed'">
      <h2>Go failed</h2>
      <p class="error" data-test="go-error">
        {{ status.error ?? 'The server reported no error.' }}
      </p>
    </template>
    <template v-else-if="status.state === 'done' && status.result !== null">
      <h2>Go finished</h2>
      <dl class="facts">
        <dt>Filed</dt>
        <dd data-test="go-filed">{{ status.result.filed }}</dd>
        <dt>Quarantined</dt>
        <dd data-test="go-quarantined">{{ status.result.quarantined }}</dd>
        <dt>Tags written</dt>
        <dd data-test="go-tags-written">{{ status.result.tags_written }}</dd>
        <dt>Tags skipped</dt>
        <dd data-test="go-tags-skipped">{{ status.result.tags_skipped }}</dd>
        <dt>Library only</dt>
        <dd data-test="go-local-only">{{ status.result.local_only }}</dd>
      </dl>
      <template v-if="status.result.pushes.length > 0">
        <h3>Pushes</h3>
        <ul class="pushes">
          <li v-for="push in status.result.pushes" :key="push.target" data-test="push">
            <span class="mono">{{ push.target }}</span>
            <span>{{ push.files }} files, {{ formatBytes(push.bytes) }}</span>
            <span :class="push.checked ? 'checked' : 'unchecked'" data-test="push-check">
              {{ push.checked ? 'Checked' : 'Not checked' }}
            </span>
          </li>
        </ul>
      </template>
      <div v-if="status.result.upload_dir !== null" class="upload" data-test="upload">
        <h3>Upload</h3>
        <p>
          {{ status.result.upload_files }} files,
          {{ formatBytes(status.result.upload_bytes) }}, are staged in:
        </p>
        <p class="path">
          <code data-test="upload-dir">{{ status.result.upload_dir }}</code>
          <button type="button" data-test="copy-upload-dir" @click="emit('copy')">
            {{ copied ? 'Copied' : 'Copy path' }}
          </button>
        </p>
        <p>
          <a
            href="https://www.amazon.com/photos"
            target="_blank"
            rel="noopener"
            data-test="photos-link"
          >
            Open Amazon Photos
          </a>
          Select Add, Upload folder, and choose the folder above.
        </p>
        <p v-if="status.result.uploaded" data-test="uploaded">
          The upload is recorded as finished.
        </p>
        <button
          v-else
          type="button"
          class="primary"
          data-test="mark-uploaded"
          @click="emit('uploaded')"
        >
          Mark uploaded
        </button>
      </div>
      <p v-else class="muted" data-test="nothing-staged">Nothing is staged for upload.</p>
    </template>
  </section>
</template>

<style scoped>
.go-panel {
  display: grid;
  gap: 0.6rem;
  margin-bottom: 1.5rem;
  padding: 1rem 1.25rem;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
}

h2,
h3,
p {
  margin: 0;
}

h2 {
  font-size: 1.1rem;
}

h3 {
  font-size: 1rem;
}

progress {
  width: 100%;
}

.error {
  color: var(--quarantine);
}

.facts {
  display: grid;
  grid-template-columns: max-content max-content;
  gap: 0.2rem 1rem;
  margin: 0;
}

dt {
  color: var(--text-2);
}

dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}

.pushes {
  display: grid;
  gap: 0.25rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.pushes li {
  display: flex;
  flex-wrap: wrap;
  gap: 1rem;
}

.checked {
  color: var(--keeper);
}

.unchecked {
  color: var(--quarantine);
}

.upload {
  display: grid;
  gap: 0.5rem;
}

.path {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
  align-items: center;
}

.path code {
  overflow-wrap: anywhere;
}
</style>
