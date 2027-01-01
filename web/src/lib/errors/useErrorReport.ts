// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { Ref } from 'vue'

import { ref } from 'vue'

export interface ErrorReport {
  /** What the latest failed request reported, until a person dismisses it. */
  error: Readonly<Ref<null | string>>
  report: (error: unknown) => void
  dismiss: () => void
}

export function useErrorReport(): ErrorReport {
  const error = ref<null | string>(null)
  return {
    error,
    report(cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    },
    dismiss() {
      error.value = null
    },
  }
}
