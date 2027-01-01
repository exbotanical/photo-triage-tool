// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'

import { neighbourEvents } from '../../../src/lib/folders/neighbours'
import { day, event, folder } from '../../support/review'

const folders = [
  event(1),
  day('2024-07-11'),
  event(2),
  day('2024-07-13'),
  event(3),
  folder({ key: 'undated', kind: 'undated', start: null, end: null }),
]

describe('neighbourEvents', () => {
  it.each([
    [0, null, 2],
    [2, 1, 3],
    [3, 2, 3],
    [4, 2, null],
    [5, 3, null],
  ])('of the folder at %i are %s and %s', (index, previous, next) => {
    expect(neighbourEvents(folders, index)).toEqual({ previous, next })
  })

  it('finds none in a list without events', () => {
    expect(neighbourEvents([day('2024-07-11'), day('2024-07-12')], 0)).toEqual({
      previous: null,
      next: null,
    })
  })
})
