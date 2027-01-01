// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { Asset, Group, Review, Summary } from '../../api/types'

export interface Partition<T> {
  unreviewed: T[]
  reviewed: T[]
}

export function assetOf(review: Review, id: number): Asset | undefined {
  return review.assets[String(id)]
}

/** The assets of the ids that the review lists, in the order of the ids. */
export function assetsOf(review: Review, ids: readonly number[]): Asset[] {
  return ids.flatMap(id => assetOf(review, id) ?? [])
}

export function partitionGroups(review: Review): Partition<Group> {
  return {
    unreviewed: review.groups.filter(group => !group.reviewed),
    reviewed: review.groups.filter(group => group.reviewed),
  }
}

/** The assets with at least one flag, in folder order. */
export function partitionFlagged(review: Review): Partition<Asset> {
  const flagged = assetsOf(
    review,
    review.folders.flatMap(folder => folder.asset_ids),
  ).filter(asset => asset.flags.length > 0)
  return {
    unreviewed: flagged.filter(asset => !asset.reviewed),
    reviewed: flagged.filter(asset => asset.reviewed),
  }
}

export function unreviewedCount(summary: Summary): number {
  return summary.groups_unreviewed + summary.flagged_unreviewed
}
