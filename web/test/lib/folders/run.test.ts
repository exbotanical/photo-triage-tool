// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'

import { dayRun } from '../../../src/lib/folders/run'
import { day, event } from '../../support/review'

const folders = [
  day('2024-07-10'),
  day('2024-07-11'),
  day('2024-07-14'),
  event(1, { start: '2024-07-15', end: '2024-07-16' }),
  day('2024-07-17'),
]

describe('dayRun', () => {
  it.each<[string, string[], null | { start: string; end: string }]>([
    ['one day', ['day:2024-07-11'], { start: '2024-07-11', end: '2024-07-11' }],
    [
      'days adjacent in the list',
      ['day:2024-07-14', 'day:2024-07-10', 'day:2024-07-11'],
      { start: '2024-07-10', end: '2024-07-14' },
    ],
    ['no day', [], null],
    ['days with a day between them', ['day:2024-07-10', 'day:2024-07-14'], null],
    ['days with an event between them', ['day:2024-07-14', 'day:2024-07-17'], null],
    ['an event', ['event:1'], null],
  ])('of %s', (_case, selected, expected) => {
    expect(dayRun(folders, new Set(selected))).toEqual(expected)
  })
})
