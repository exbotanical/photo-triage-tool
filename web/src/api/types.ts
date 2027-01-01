// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

// The JSON shapes of the review server's API. Field names are snake_case, as the Rust server
// names them.

export type Decision = 'keep' | 'quarantine'

export type Confidence = 'high' | 'low' | 'medium'

export type AssetKind = 'live' | 'motion' | 'photo' | 'raw_pair' | 'video'

export type Flag = 'black' | 'blurry' | 'pocket' | 'screenshot' | 'short_video'

export type TagSource = 'google_people' | 'manual' | 'ml'

export type FileRole = 'cover' | 'edit' | 'live_video' | 'primary' | 'raw' | 'sidecar'

export interface Tag {
  tag: string
  source: TagSource
}

export interface AssetFile {
  id: number
  name: string
  role: FileRole
  size: number
  mime: null | string
}

export interface Asset {
  id: number
  kind: AssetKind
  owner: string
  /** Local wall-clock capture time, `YYYY-MM-DDTHH:MM:SS`; null when no source dates the asset. */
  capture: null | string
  confidence: Confidence
  /** `City, CC` from the asset's GPS position, or null. */
  place: null | string
  decision: Decision
  /** The decision the scan pre-selected. */
  proposed: Decision
  /** True once a person set the decision, or accepted the asset's group. */
  reviewed: boolean
  flags: Flag[]
  group_id: null | number
  tags: Tag[]
  width: null | number
  height: null | number
  duration_s: null | number
  files: AssetFile[]
  /** The library folder the asset is filed into, such as `2024/2024-07-12_Lisbon`. */
  folder: string
}

export type FolderKind = 'day' | 'event' | 'undated'

/** One event, one day without an event, or the undated folder. */
export interface Folder {
  /** `event:<id>`, `day:YYYY-MM-DD`, or `undated`. */
  key: string
  kind: FolderKind
  event_id: null | number
  /** The event's name; empty for a day or the undated folder. */
  name: string
  /** The scan's proposed label for an event, such as `Lisbon-PT`; empty otherwise. */
  proposed_name: string
  /** First and last day, `YYYY-MM-DD`; null for the undated folder. */
  start: null | string
  end: null | string
  place: null | string
  /** Tags of the event, written into every file of every asset in it. */
  tags: string[]
  /** In capture order. */
  asset_ids: number[]
  /** The library folder, such as `2024/2024-07-12_Lisbon`. */
  path: string
}

export type GroupKind = 'copy' | 'near'

export interface Group {
  id: number
  kind: GroupKind
  /** Ranked; the first is the pre-selected keeper. */
  asset_ids: number[]
  keeper_id: number
  reviewed: boolean
}

export interface Summary {
  /** Assets waiting for Go. */
  assets: number
  keep: number
  quarantine: number
  /** Files the scan set aside as byte-identical copies of other files. */
  exact_duplicates: number
  groups_unreviewed: number
  flagged_unreviewed: number
  undated: number
}

export type GoState = 'done' | 'failed' | 'idle' | 'running'

export interface Push {
  target: string
  files: number
  bytes: number
  /** True once `rclone check` matched every pushed file. */
  checked: boolean
}

export interface GoResult {
  filed: number
  quarantined: number
  tags_written: number
  /** Files whose format the tag writer cannot verify, which keep their tags in the catalog only. */
  tags_skipped: number
  /** The folder to select in Amazon Photos' "Upload folder"; null when nothing is staged. */
  upload_dir: null | string
  upload_files: number
  upload_bytes: number
  pushes: Push[]
  /** Filed files that no destination has room for; they stay in the library only. */
  local_only: number
  /** True once a person reported the browser upload as finished. */
  uploaded: boolean
}

export interface GoStatus {
  state: GoState
  /** A short description of the current step, such as `writing tags`. */
  step: string
  done: number
  total: number
  error: null | string
  result: GoResult | null
}

export interface Review {
  summary: Summary
  /** In chronological order; the undated folder is last. */
  folders: Folder[]
  /** Keyed by the asset's id as a string. */
  assets: Record<string, Asset>
  groups: Group[]
  go: GoStatus
}

export interface DecisionBody {
  decision: Decision
}

export interface TagsBody {
  tags: string[]
}

export interface EventBody {
  name: string
  tags: string[]
}

export interface NewEventBody {
  name: string
  /** `YYYY-MM-DD`, inclusive. */
  start: string
  end: string
}

export interface MergeBody {
  into: number
}
