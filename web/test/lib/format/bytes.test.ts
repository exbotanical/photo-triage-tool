// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'

import { formatBytes } from '../../../src/lib/format/bytes'

describe('formatBytes', () => {
  it.each([
    [0, '0 B'],
    [999, '999 B'],
    [1000, '1.0 kB'],
    [2_400_000, '2.4 MB'],
    [999_949, '999.9 kB'],
    [999_999_999, '1.0 GB'],
    [7_200_000_000, '7.2 GB'],
    [3_000_000_000_000_000, '3000.0 TB'],
  ])('formats %i bytes as %s', (bytes, expected) => {
    expect(formatBytes(bytes)).toBe(expected)
  })
})
