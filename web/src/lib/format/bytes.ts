// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

const UNITS = ['kB', 'MB', 'GB', 'TB']

// A value from 999.95 up rounds to 1000.0 at one decimal place, so it moves to the next unit.
const ROUNDS_BELOW_1000 = 999.95

/** Formats a byte count in decimal units with one decimal place, such as `4.2 MB`. */
export function formatBytes(bytes: number): string {
  if (bytes < 1000) {
    return `${bytes} B`
  }
  let value = bytes
  let unit = 'B'
  for (const next of UNITS) {
    if (value < ROUNDS_BELOW_1000) {
      break
    }
    value /= 1000
    unit = next
  }
  return `${value.toFixed(1)} ${unit}`
}
