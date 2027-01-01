// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'

import { isAsset, isGoStatus, isReview } from '../../src/api/guards'
import { asset, goStatus, result, sample } from '../support/review'

describe('isReview', () => {
  it('accepts a review', () => {
    expect(isReview(sample())).toBe(true)
  })

  it.each<[string, unknown]>([
    ['null', null],
    ['an array', []],
    [
      'a summary with a negative count',
      { ...sample(), summary: { ...sample().summary, keep: -1 } },
    ],
    [
      'a folder of an unknown kind',
      { ...sample(), folders: [{ ...sample().folders[0], kind: 'week' }] },
    ],
    ['an asset map that holds a non-asset', { ...sample(), assets: { 1: { id: 1 } } }],
    [
      'a group without a keeper',
      { ...sample(), groups: [{ id: 1, kind: 'near', asset_ids: [], reviewed: false }] },
    ],
    ['a missing Go status', { ...sample(), go: undefined }],
  ])('rejects %s', (_case, value) => {
    expect(isReview(value)).toBe(false)
  })
})

describe('isAsset', () => {
  it.each<[string, unknown, boolean]>([
    ['an asset', asset(), true],
    [
      'an undated asset without dimensions',
      asset({ capture: null, width: null, height: null }),
      true,
    ],
    ['a fractional duration', asset({ duration_s: 12.5 }), true],
    ['an unknown flag', { ...asset(), flags: ['dark'] }, false],
    [
      'an unknown tag source',
      { ...asset(), tags: [{ tag: 'a', source: 'exif' }] },
      false,
    ],
    [
      'a file of an unknown role',
      { ...asset(), files: [{ id: 1, name: 'a', role: 'thumb', size: 1, mime: null }] },
      false,
    ],
    ['a fractional id', { ...asset(), id: 1.5 }, false],
    [
      'a non-finite duration',
      { ...asset(), duration_s: Number.POSITIVE_INFINITY },
      false,
    ],
  ])('judges %s', (_case, value, expected) => {
    expect(isAsset(value)).toBe(expected)
  })
})

describe('isGoStatus', () => {
  it.each<[string, unknown, boolean]>([
    ['an idle status', goStatus(), true],
    ['a finished status', goStatus({ state: 'done', result: result() }), true],
    [
      'a result with nothing staged',
      goStatus({ state: 'done', result: result({ upload_dir: null }) }),
      true,
    ],
    ['an unknown state', { ...goStatus(), state: 'paused' }, false],
    [
      'a push without a check state',
      {
        ...goStatus(),
        result: { ...result(), pushes: [{ target: 'a', files: 1, bytes: 1 }] },
      },
      false,
    ],
  ])('judges %s', (_case, value, expected) => {
    expect(isGoStatus(value)).toBe(expected)
  })
})
