// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

/** Formats a folder's first and last day; a folder without days is undated. */
export function formatRange(start: null | string, end: null | string): string {
  if (start === null || end === null) {
    return 'Undated'
  }
  return start === end ? start : `${start} – ${end}`
}

/** Formats a `YYYY-MM-DDTHH:MM:SS` capture time as `YYYY-MM-DD HH:MM:SS`. */
export function formatCapture(capture: null | string): string {
  return capture === null ? 'Unknown' : capture.replace('T', ' ')
}
