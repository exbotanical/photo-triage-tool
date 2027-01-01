// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { Ref } from 'vue'

import { onScopeDispose, ref } from 'vue'

import { fetchGo, markUploaded, startGo } from '../../api/client'

import type { Fetch } from '../../api/client'
import type { GoStatus } from '../../api/types'

/** How often the page asks for the status of a running Go. */
export const GO_POLL_INTERVAL_MS = 1000

export interface GoControl {
  /** The latest status; null until the review or a Go request reports one. */
  status: Readonly<Ref<GoStatus | null>>
  /** Records a status that another response carried, and polls while it is running. */
  track: (status: GoStatus) => void
  start: () => Promise<void>
  markUploaded: () => Promise<void>
}

/**
 * Starts Go and polls its status while it runs. `settled` runs when a running Go is seen to be
 * done or failed; `report` receives failures.
 */
export function useGo(
  fetcher: Fetch,
  report: (error: unknown) => void,
  settled: () => void,
  intervalMs = GO_POLL_INTERVAL_MS,
): GoControl {
  const status = ref<GoStatus | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined
  let disposed = false

  function track(next: GoStatus): void {
    const wasRunning = status.value?.state === 'running'
    status.value = next
    clearTimeout(timer)
    timer = undefined
    if (next.state === 'running') {
      schedule()
    } else if (wasRunning) {
      settled()
    }
  }

  function schedule(): void {
    if (!disposed) {
      timer = setTimeout(() => void poll(), intervalMs)
    }
  }

  async function poll(): Promise<void> {
    timer = undefined
    try {
      track(await fetchGo(fetcher))
    } catch (error) {
      report(error)
      schedule()
    }
  }

  async function send(call: () => Promise<GoStatus>): Promise<void> {
    try {
      track(await call())
    } catch (error) {
      report(error)
    }
  }

  onScopeDispose(() => {
    disposed = true
    clearTimeout(timer)
  })

  return {
    status,
    track,
    start: async () => send(async () => startGo(fetcher)),
    markUploaded: async () => send(async () => markUploaded(fetcher)),
  }
}
