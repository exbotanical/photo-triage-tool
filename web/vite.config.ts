// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'

// The address that `photo-triage-tool review` listens on by default.
const reviewApi = 'http://127.0.0.1:8341'

export default defineConfig({
  plugins: [vue()],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
  },
  server: {
    host: '127.0.0.1',
    port: 5173,
    strictPort: true,
    proxy: {
      // The server rejects a write whose Origin is not its own.
      '/api': { target: reviewApi, changeOrigin: true, headers: { origin: reviewApi } },
    },
  },
  preview: {
    host: '127.0.0.1',
    port: 4173,
    strictPort: true,
  },
  test: {
    environment: 'happy-dom',
    include: ['test/**/*.test.ts'],
    coverage: {
      provider: 'v8',
      include: ['src/**/*.{ts,vue}'],
      exclude: ['src/main.ts', 'src/env.d.ts'],
      thresholds: { lines: 90 },
    },
  },
})
