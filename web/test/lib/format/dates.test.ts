// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'

import { formatCapture, formatRange } from '../../../src/lib/format/dates'

describe('formatRange', () => {
  it.each<[null | string, null | string, string]>([
    [null, null, 'Undated'],
    ['2024-07-12', '2024-07-12', '2024-07-12'],
    ['2024-07-12', '2024-07-14', '2024-07-12 – 2024-07-14'],
  ])('formats %s to %s as %s', (start, end, expected) => {
    expect(formatRange(start, end)).toBe(expected)
  })
})

describe('formatCapture', () => {
  it.each<[null | string, string]>([
    [null, 'Unknown'],
    ['2024-07-12T14:03:22', '2024-07-12 14:03:22'],
  ])('formats %s as %s', (capture, expected) => {
    expect(formatCapture(capture)).toBe(expected)
  })
})
