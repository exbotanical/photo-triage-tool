// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { Folder } from '../../api/types'

export interface Neighbours {
  previous: null | number
  next: null | number
}

/** The ids of the nearest events before and after the folder at `index`. */
export function neighbourEvents(folders: readonly Folder[], index: number): Neighbours {
  return {
    previous: eventIdOf(folders.slice(0, index).reverse().find(isEvent)),
    next: eventIdOf(folders.slice(index + 1).find(isEvent)),
  }
}

function isEvent(folder: Folder): boolean {
  return folder.kind === 'event' && folder.event_id !== null
}

function eventIdOf(folder: Folder | undefined): null | number {
  return folder?.event_id ?? null
}
