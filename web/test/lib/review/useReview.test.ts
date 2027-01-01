// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'
import { effectScope } from 'vue'

import { useReview } from '../../../src/lib/review/useReview'
import { Gate } from '../../support/gate'
import { sample } from '../../support/review'
import { FakeServer } from '../../support/server'

function setUp(server = new FakeServer()) {
  const reported: unknown[] = []
  const scope = effectScope()
  const state = scope.run(() => useReview(server.fetch, error => reported.push(error)))
  if (state === undefined) {
    throw new Error('the scope did not run')
  }
  return { server, state, reported }
}

describe('useReview', () => {
  it('loads the review', async () => {
    const { server, state } = setUp()
    await state.load()
    expect(state.review.value).toEqual(server.review)
  })

  it('applies a decision and reloads the summary it changes', async () => {
    const { state } = setUp()
    await state.load()
    await state.decide(3, 'keep')
    expect({
      decision: state.review.value?.assets['3']?.decision,
      keep: state.review.value?.summary.keep,
      flagged: state.review.value?.summary.flagged_unreviewed,
    }).toEqual({ decision: 'keep', keep: 4, flagged: 0 })
  })

  it('applies tags to the asset', async () => {
    const { state } = setUp()
    await state.load()
    await state.setTags(1, ['dunes'])
    expect(state.review.value?.assets['1']?.tags).toEqual([
      { tag: 'dunes', source: 'manual' },
    ])
  })

  it.each<[string, (state: ReturnType<typeof setUp>['state']) => Promise<void>, unknown]>(
    [
      [
        'renaming an event',
        async state => state.updateEvent(7, { name: 'Sintra', tags: [] }),
        'Sintra',
      ],
      ['removing an event', async state => state.removeEvent(7), ''],
    ],
  )('applies the review that %s answers', async (_case, act, name) => {
    const { state } = setUp()
    await state.load()
    await act(state)
    expect(state.review.value?.folders[1]?.name).toBe(name)
  })

  it('applies the review that creating and merging events answer', async () => {
    const { state } = setUp()
    await state.load()
    await state.createEvent({ name: 'Beach', start: '2024-07-14', end: '2024-07-14' })
    const created = state.review.value?.folders.at(-1)?.event_id
    if (created === null || created === undefined) {
      throw new Error('the event was not created')
    }
    await state.mergeEvent(created, 7)
    expect(state.review.value?.folders.map(folder => folder.asset_ids)).toEqual([
      [1, 2],
      [3, 4, 5],
    ])
  })

  it('applies an accepted group', async () => {
    const { state } = setUp()
    await state.load()
    await state.acceptGroup(1)
    expect(state.review.value?.summary.groups_unreviewed).toBe(0)
  })

  it.each<[string, (state: ReturnType<typeof setUp>['state']) => Promise<void>]>([
    ['a load', async state => state.load()],
    ['a decision', async state => state.decide(1, 'keep')],
    ['a tag change', async state => state.setTags(1, [])],
    ['an event change', async state => state.updateEvent(7, { name: 'a', tags: [] })],
  ])('reports %s that fails and keeps the review', async (_case, act) => {
    const { server, state, reported } = setUp()
    await state.load()
    server.failure = 500
    await act(state)
    expect({ review: state.review.value, reported: reported.length }).toEqual({
      review: sample(),
      reported: 1,
    })
  })

  it('discards a load that answers after a later change', async () => {
    const { server, state } = setUp()
    await state.load()
    const gate = new Gate()
    server.hold = gate.promise
    const stale = state.load()
    server.hold = null
    await state.updateEvent(7, { name: 'Sintra', tags: [] })
    gate.open()
    await stale
    expect(state.review.value?.folders[1]?.name).toBe('Sintra')
  })
})
