// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type {
  Asset,
  AssetFile,
  Folder,
  GoResult,
  GoStatus,
  Group,
  Review,
  Summary,
} from '../../src/api/types'

export function file(fields: Partial<AssetFile> = {}): AssetFile {
  return {
    id: 100,
    name: 'IMG_0001.HEIC',
    role: 'primary',
    size: 2_400_000,
    mime: 'image/heic',
    ...fields,
  }
}

export function asset(fields: Partial<Asset> = {}): Asset {
  const id = fields.id ?? 1
  return {
    id,
    kind: 'photo',
    owner: 'ana',
    capture: '2024-07-12T14:03:22',
    confidence: 'high',
    place: 'Lisbon, PT',
    decision: 'keep',
    proposed: 'keep',
    reviewed: false,
    flags: [],
    group_id: null,
    tags: [],
    width: 4032,
    height: 3024,
    duration_s: null,
    files: [file({ id: id * 100 })],
    folder: '2024/2024-07-12_Lisbon',
    ...fields,
  }
}

export function folder(fields: Partial<Folder> = {}): Folder {
  return {
    key: 'day:2024-07-12',
    kind: 'day',
    event_id: null,
    name: '',
    proposed_name: '',
    start: '2024-07-12',
    end: '2024-07-12',
    place: 'Lisbon, PT',
    tags: [],
    asset_ids: [],
    path: '2024/2024-07-12',
    ...fields,
  }
}

export function event(id: number, fields: Partial<Folder> = {}): Folder {
  return folder({
    key: `event:${id}`,
    kind: 'event',
    event_id: id,
    name: `Event ${id}`,
    proposed_name: 'Lisbon-PT',
    path: `2024/2024-07-12_Event-${id}`,
    ...fields,
  })
}

export function day(date: string, fields: Partial<Folder> = {}): Folder {
  return folder({
    key: `day:${date}`,
    start: date,
    end: date,
    path: `2024/${date}`,
    ...fields,
  })
}

export function group(fields: Partial<Group> = {}): Group {
  return { id: 1, kind: 'near', asset_ids: [], keeper_id: 0, reviewed: false, ...fields }
}

export function summary(fields: Partial<Summary> = {}): Summary {
  return {
    assets: 0,
    keep: 0,
    quarantine: 0,
    exact_duplicates: 0,
    groups_unreviewed: 0,
    flagged_unreviewed: 0,
    undated: 0,
    ...fields,
  }
}

export function result(fields: Partial<GoResult> = {}): GoResult {
  return {
    filed: 3,
    quarantined: 1,
    tags_written: 3,
    tags_skipped: 0,
    upload_dir: '/srv/photos/upload/2024-07-12',
    upload_files: 3,
    upload_bytes: 7_200_000,
    pushes: [{ target: 'nas:photos', files: 3, bytes: 7_200_000, checked: true }],
    local_only: 0,
    uploaded: false,
    ...fields,
  }
}

export function goStatus(fields: Partial<GoStatus> = {}): GoStatus {
  return {
    state: 'idle',
    step: '',
    done: 0,
    total: 0,
    error: null,
    result: null,
    ...fields,
  }
}

/** A review whose assets are the given ones, each in the folder that lists it. */
export function review(
  folders: Folder[],
  assets: Asset[],
  fields: Partial<Omit<Review, 'assets' | 'folders'>> = {},
): Review {
  return {
    summary: summary({ assets: assets.length }),
    folders,
    assets: Object.fromEntries(assets.map(item => [String(item.id), item])),
    groups: [],
    go: goStatus(),
    ...fields,
  }
}

/**
 * Three days, the middle one an event, five assets: a near-duplicate pair (1 and 2), a blurry
 * asset (3), a reviewed screenshot (4), and a video (5).
 */
export function sample(): Review {
  const assets = [
    asset({ id: 1, group_id: 1, tags: [{ tag: 'beach', source: 'manual' }] }),
    asset({
      id: 2,
      group_id: 1,
      proposed: 'quarantine',
      decision: 'quarantine',
      width: 2016,
      height: 1512,
    }),
    asset({ id: 3, flags: ['blurry'], proposed: 'quarantine', decision: 'quarantine' }),
    asset({ id: 4, flags: ['screenshot'], reviewed: true }),
    asset({
      id: 5,
      kind: 'video',
      duration_s: 12.5,
      files: [file({ id: 500, name: 'VID_0005.MP4', mime: 'video/mp4' })],
    }),
  ]
  const folders = [
    day('2024-07-11', { asset_ids: [1, 2] }),
    event(7, {
      start: '2024-07-12',
      end: '2024-07-13',
      asset_ids: [3, 4],
      tags: ['trip'],
    }),
    day('2024-07-14', { asset_ids: [5] }),
  ]
  return review(folders, assets, {
    summary: summary({
      assets: 5,
      keep: 3,
      quarantine: 2,
      groups_unreviewed: 1,
      flagged_unreviewed: 1,
    }),
    groups: [group({ id: 1, asset_ids: [1, 2], keeper_id: 1 })],
  })
}
