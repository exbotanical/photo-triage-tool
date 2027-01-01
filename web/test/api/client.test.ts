// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { describe, expect, it } from 'vitest'

import {
  acceptGroup,
  ApiError,
  createEvent,
  deleteEvent,
  fetchGo,
  fetchReview,
  markUploaded,
  mergeEvent,
  putDecision,
  putEvent,
  putTags,
  startGo,
} from '../../src/api/client'
import { event, review } from '../support/review'
import { FakeServer } from '../support/server'

import type { Fetch } from '../../src/api/client'
import type { Decision } from '../../src/api/types'

const notJson: Fetch = async () => new Response('<html>', { status: 200 })
const unexpected: Fetch = async () => Response.json({ summary: 'none' })

function failing(status: number): Fetch {
  const server = new FakeServer()
  server.failure = status
  return server.fetch
}

function unreachable(): Fetch {
  const server = new FakeServer()
  server.unreachable = true
  return server.fetch
}

describe('fetchReview', () => {
  it('returns the review', async () => {
    const server = new FakeServer()
    await expect(fetchReview(server.fetch)).resolves.toEqual(server.review)
  })

  it.each<[string, () => Fetch]>([
    ['an error status', () => failing(500)],
    ['a network failure', unreachable],
    ['a body that is not JSON', () => notJson],
    ['a body that is not a review', () => unexpected],
  ])('rejects %s', async (_case, fetcher) => {
    await expect(fetchReview(fetcher())).rejects.toBeInstanceOf(ApiError)
  })
})

describe('the asset requests', () => {
  it.each<Decision>(['keep', 'quarantine'])('set the decision %s', async decision => {
    const server = new FakeServer()
    const updated = await putDecision(server.fetch, 2, { decision })
    expect([updated.decision, updated.reviewed]).toEqual([decision, true])
  })

  it('replace the manual tags', async () => {
    const server = new FakeServer()
    const updated = await putTags(server.fetch, 1, { tags: ['dunes', 'sunset'] })
    expect(updated.tags).toEqual([
      { tag: 'dunes', source: 'manual' },
      { tag: 'sunset', source: 'manual' },
    ])
  })

  it.each<[string, () => Fetch]>([
    ['an unknown asset', () => new FakeServer(review([], [])).fetch],
    ['a forbidden request', () => failing(403)],
    ['a body that is not an asset', () => unexpected],
  ])('reject %s', async (_case, fetcher) => {
    await expect(putDecision(fetcher(), 1, { decision: 'keep' })).rejects.toBeInstanceOf(
      ApiError,
    )
  })
})

describe('the event requests', () => {
  it('rename an event and set its tags', async () => {
    const server = new FakeServer()
    const next = await putEvent(server.fetch, 7, { name: 'Sintra', tags: ['hike'] })
    expect(next.folders[1]).toMatchObject({ name: 'Sintra', tags: ['hike'] })
  })

  it('create an event over days', async () => {
    const server = new FakeServer()
    const next = await createEvent(server.fetch, {
      name: 'Beach',
      start: '2024-07-14',
      end: '2024-07-14',
    })
    expect(next.folders.map(folder => folder.kind)).toEqual(['day', 'event', 'event'])
  })

  it('merge an event into another', async () => {
    const server = new FakeServer(review([event(1, { asset_ids: [1] }), event(2)], []))
    const next = await mergeEvent(server.fetch, 1, { into: 2 })
    expect(next.folders).toMatchObject([{ event_id: 2, asset_ids: [1] }])
  })

  it('remove an event', async () => {
    const server = new FakeServer()
    const next = await deleteEvent(server.fetch, 7)
    expect(next.folders.map(folder => folder.kind)).toEqual(['day', 'day', 'day'])
  })

  it('reject a body that is not a review', async () => {
    await expect(deleteEvent(unexpected, 7)).rejects.toBeInstanceOf(ApiError)
  })
})

describe('acceptGroup', () => {
  it('sets each member to its proposed decision', async () => {
    const server = new FakeServer()
    const next = await acceptGroup(server.fetch, 1)
    expect([next.groups[0]?.reviewed, next.assets['2']?.decision]).toEqual([
      true,
      'quarantine',
    ])
  })
})

describe('the Go requests', () => {
  it('start Go, report its progress, and record the upload', async () => {
    const server = new FakeServer()
    server.goSteps = 2
    const states = [
      await startGo(server.fetch),
      await fetchGo(server.fetch),
      await fetchGo(server.fetch),
    ].map(status => [status.state, status.done])
    const uploaded = await markUploaded(server.fetch)
    expect([states, uploaded.result?.uploaded]).toEqual([
      [
        ['running', 0],
        ['running', 1],
        ['done', 2],
      ],
      true,
    ])
  })

  it.each<[string, () => Fetch]>([
    ['a conflict', () => new FakeServer(review([], [])).fetch],
    ['a body that is not a status', () => unexpected],
  ])('reject %s', async (_case, fetcher) => {
    await expect(startGo(fetcher())).rejects.toBeInstanceOf(ApiError)
  })
})
