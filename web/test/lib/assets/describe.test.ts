// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'

import {
  assetSize,
  dimensions,
  manualTags,
  playableFile,
} from '../../../src/lib/assets/describe'
import { asset, file } from '../../support/review'

import type { Asset } from '../../../src/api/types'

const still = file({ id: 1, role: 'primary' })
const motion = file({ id: 2, role: 'live_video' })

describe('playableFile', () => {
  it.each<[string, Asset, null | number]>([
    ['a photo', asset({ files: [still] }), null],
    ['a video', asset({ kind: 'video', files: [still] }), 1],
    ['a live photo', asset({ kind: 'live', files: [still, motion] }), 2],
    ['a live photo without its video', asset({ kind: 'live', files: [still] }), null],
    ['a motion photo', asset({ kind: 'motion', files: [still, motion] }), null],
  ])('of %s is file %s', (_case, subject, expected) => {
    expect(playableFile(subject)?.id ?? null).toBe(expected)
  })
})

describe('dimensions', () => {
  it.each<[null | number, null | number, null | string]>([
    [4032, 3024, '4032 × 3024'],
    [null, 3024, null],
    [4032, null, null],
  ])('of %s by %s is %s', (width, height, expected) => {
    expect(dimensions(asset({ width, height }))).toBe(expected)
  })
})

describe('assetSize', () => {
  it('adds the sizes of every file', () => {
    expect(assetSize(asset({ files: [file({ size: 10 }), file({ size: 32 })] }))).toBe(42)
  })
})

describe('manualTags', () => {
  it('lists only the tags a person set', () => {
    const subject = asset({
      tags: [
        { tag: 'beach', source: 'manual' },
        { tag: 'Ana', source: 'google_people' },
        { tag: 'sea', source: 'ml' },
        { tag: 'trip', source: 'manual' },
      ],
    })
    expect(manualTags(subject)).toEqual(['beach', 'trip'])
  })
})
