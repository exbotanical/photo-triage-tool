// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { Asset, AssetFile, Flag } from '../../api/types'

export const FLAG_LABELS: Record<Flag, string> = {
  black: 'Black frame',
  pocket: 'Pocket shot',
  blurry: 'Blurry',
  short_video: 'Short video',
  screenshot: 'Screenshot',
}

/** The total size of the asset's files. */
export function assetSize(asset: Asset): number {
  return asset.files.reduce((total, file) => total + file.size, 0)
}

/** `width × height` in pixels, or null when the scan did not read them. */
export function dimensions(asset: Asset): null | string {
  return asset.width === null || asset.height === null
    ? null
    : `${asset.width} × ${asset.height}`
}

/** The file a `<video>` element plays for the asset, or null for a still. */
export function playableFile(asset: Asset): AssetFile | null {
  const role =
    asset.kind === 'video' ? 'primary' : asset.kind === 'live' ? 'live_video' : null
  return asset.files.find(file => file.role === role) ?? null
}

export function manualTags(asset: Asset): string[] {
  return asset.tags.filter(tag => tag.source === 'manual').map(tag => tag.tag)
}
