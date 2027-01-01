// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { Folder } from '../../api/types'

export interface DayRun {
  start: string
  end: string
}

/**
 * The date range of the selected day folders when they are adjacent in `folders`, with no
 * other folder between them; null when none is selected or they are not adjacent.
 */
export function dayRun(
  folders: readonly Folder[],
  selected: ReadonlySet<string>,
): DayRun | null {
  const indexes = folders.flatMap((folder, index) =>
    selected.has(folder.key) ? [index] : [],
  )
  const first = indexes[0]
  const last = indexes.at(-1)
  if (first === undefined || last === undefined || last - first + 1 !== indexes.length) {
    return null
  }
  const start = folders[first]?.start
  const end = folders[last]?.end
  const days = indexes.every(index => folders[index]?.kind === 'day')
  return days && typeof start === 'string' && typeof end === 'string'
    ? { start, end }
    : null
}
