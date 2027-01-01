// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'

import {
  assetsOf,
  partitionFlagged,
  partitionGroups,
} from '../../../src/lib/review/select'
import { group, sample } from '../../support/review'

describe('assetsOf', () => {
  it('returns the listed assets in order and skips ids the review lacks', () => {
    expect(assetsOf(sample(), [3, 99, 1]).map(item => item.id)).toEqual([3, 1])
  })
})

describe('partitionGroups', () => {
  it('separates the reviewed groups', () => {
    const review = {
      ...sample(),
      groups: [group({ id: 1 }), group({ id: 2, reviewed: true }), group({ id: 3 })],
    }
    const { unreviewed, reviewed } = partitionGroups(review)
    expect([unreviewed.map(item => item.id), reviewed.map(item => item.id)]).toEqual([
      [1, 3],
      [2],
    ])
  })
})

describe('partitionFlagged', () => {
  it('lists the flagged assets in folder order and separates the reviewed ones', () => {
    const { unreviewed, reviewed } = partitionFlagged(sample())
    expect([unreviewed.map(item => item.id), reviewed.map(item => item.id)]).toEqual([
      [3],
      [4],
    ])
  })
})
