// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type {
  Asset,
  AssetFile,
  AssetKind,
  Confidence,
  Decision,
  FileRole,
  Flag,
  Folder,
  FolderKind,
  GoResult,
  GoState,
  GoStatus,
  Group,
  GroupKind,
  Push,
  Review,
  Summary,
  Tag,
  TagSource,
} from './types'

type Fields = Partial<Record<string, unknown>>

const DECISIONS: readonly Decision[] = ['keep', 'quarantine']
const CONFIDENCES: readonly Confidence[] = ['high', 'medium', 'low']
const ASSET_KINDS: readonly AssetKind[] = ['photo', 'video', 'live', 'motion', 'raw_pair']
const FLAGS: readonly Flag[] = ['black', 'pocket', 'blurry', 'short_video', 'screenshot']
const TAG_SOURCES: readonly TagSource[] = ['manual', 'google_people', 'ml']
const FILE_ROLES: readonly FileRole[] = [
  'primary',
  'live_video',
  'edit',
  'sidecar',
  'raw',
  'cover',
]
const FOLDER_KINDS: readonly FolderKind[] = ['event', 'day', 'undated']
const GROUP_KINDS: readonly GroupKind[] = ['near', 'copy']
const GO_STATES: readonly GoState[] = ['idle', 'running', 'done', 'failed']

function isFields(value: unknown): value is Fields {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isOneOf<T extends string>(options: readonly T[]) {
  return (value: unknown): value is T => options.some(option => option === value)
}

function isString(value: unknown): value is string {
  return typeof value === 'string'
}

function isBoolean(value: unknown): value is boolean {
  return typeof value === 'boolean'
}

function isCount(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 0
}

function isNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value)
}

function orNull<T>(guard: (value: unknown) => value is T) {
  return (value: unknown): value is null | T => value === null || guard(value)
}

function isArrayOf<T>(value: unknown, guard: (item: unknown) => item is T): value is T[] {
  return Array.isArray(value) && value.every(item => guard(item))
}

const isDecision = isOneOf(DECISIONS)
const isConfidence = isOneOf(CONFIDENCES)
const isAssetKind = isOneOf(ASSET_KINDS)
const isFlag = isOneOf(FLAGS)
const isTagSource = isOneOf(TAG_SOURCES)
const isFileRole = isOneOf(FILE_ROLES)
const isFolderKind = isOneOf(FOLDER_KINDS)
const isGroupKind = isOneOf(GROUP_KINDS)
const isGoState = isOneOf(GO_STATES)
const isOptionalString = orNull(isString)
const isOptionalCount = orNull(isCount)
const isOptionalNumber = orNull(isNumber)

function isTag(value: unknown): value is Tag {
  return isFields(value) && isString(value.tag) && isTagSource(value.source)
}

function isAssetFile(value: unknown): value is AssetFile {
  return (
    isFields(value) &&
    isCount(value.id) &&
    isString(value.name) &&
    isFileRole(value.role) &&
    isCount(value.size) &&
    isOptionalString(value.mime)
  )
}

export function isAsset(value: unknown): value is Asset {
  return (
    isFields(value) &&
    isCount(value.id) &&
    isAssetKind(value.kind) &&
    isString(value.owner) &&
    isOptionalString(value.capture) &&
    isConfidence(value.confidence) &&
    isOptionalString(value.place) &&
    isDecision(value.decision) &&
    isDecision(value.proposed) &&
    isBoolean(value.reviewed) &&
    isArrayOf(value.flags, isFlag) &&
    isOptionalCount(value.group_id) &&
    isArrayOf(value.tags, isTag) &&
    isOptionalCount(value.width) &&
    isOptionalCount(value.height) &&
    isOptionalNumber(value.duration_s) &&
    isArrayOf(value.files, isAssetFile) &&
    isString(value.folder)
  )
}

function isFolder(value: unknown): value is Folder {
  return (
    isFields(value) &&
    isString(value.key) &&
    isFolderKind(value.kind) &&
    isOptionalCount(value.event_id) &&
    isString(value.name) &&
    isString(value.proposed_name) &&
    isOptionalString(value.start) &&
    isOptionalString(value.end) &&
    isOptionalString(value.place) &&
    isArrayOf(value.tags, isString) &&
    isArrayOf(value.asset_ids, isCount) &&
    isString(value.path)
  )
}

function isGroup(value: unknown): value is Group {
  return (
    isFields(value) &&
    isCount(value.id) &&
    isGroupKind(value.kind) &&
    isArrayOf(value.asset_ids, isCount) &&
    isCount(value.keeper_id) &&
    isBoolean(value.reviewed)
  )
}

function isSummary(value: unknown): value is Summary {
  return (
    isFields(value) &&
    isCount(value.assets) &&
    isCount(value.keep) &&
    isCount(value.quarantine) &&
    isCount(value.exact_duplicates) &&
    isCount(value.groups_unreviewed) &&
    isCount(value.flagged_unreviewed) &&
    isCount(value.undated)
  )
}

function isPush(value: unknown): value is Push {
  return (
    isFields(value) &&
    isString(value.target) &&
    isCount(value.files) &&
    isCount(value.bytes) &&
    isBoolean(value.checked)
  )
}

function isGoResult(value: unknown): value is GoResult {
  return (
    isFields(value) &&
    isCount(value.filed) &&
    isCount(value.quarantined) &&
    isCount(value.tags_written) &&
    isCount(value.tags_skipped) &&
    isOptionalString(value.upload_dir) &&
    isCount(value.upload_files) &&
    isCount(value.upload_bytes) &&
    isArrayOf(value.pushes, isPush) &&
    isCount(value.local_only) &&
    isBoolean(value.uploaded)
  )
}

export function isGoStatus(value: unknown): value is GoStatus {
  return (
    isFields(value) &&
    isGoState(value.state) &&
    isString(value.step) &&
    isCount(value.done) &&
    isCount(value.total) &&
    isOptionalString(value.error) &&
    (value.result === null || isGoResult(value.result))
  )
}

function isAssetRecord(value: unknown): value is Record<string, Asset> {
  return isFields(value) && Object.values(value).every(asset => isAsset(asset))
}

export function isReview(value: unknown): value is Review {
  return (
    isFields(value) &&
    isSummary(value.summary) &&
    isArrayOf(value.folders, isFolder) &&
    isAssetRecord(value.assets) &&
    isArrayOf(value.groups, isGroup) &&
    isGoStatus(value.go)
  )
}
