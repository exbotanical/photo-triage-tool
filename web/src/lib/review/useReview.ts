// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { Ref } from 'vue'

import { ref } from 'vue'

import {
  acceptGroup,
  createEvent,
  deleteEvent,
  fetchReview,
  mergeEvent,
  putDecision,
  putEvent,
  putTags,
} from '../../api/client'

import type { Fetch } from '../../api/client'
import type { Asset, Decision, EventBody, NewEventBody, Review } from '../../api/types'

export interface ReviewState {
  /** The latest review; null until the first load succeeds. */
  review: Readonly<Ref<null | Review>>
  load: () => Promise<void>
  decide: (assetId: number, decision: Decision) => Promise<void>
  setTags: (assetId: number, tags: string[]) => Promise<void>
  updateEvent: (eventId: number, body: EventBody) => Promise<void>
  createEvent: (body: NewEventBody) => Promise<void>
  mergeEvent: (eventId: number, into: number) => Promise<void>
  removeEvent: (eventId: number) => Promise<void>
  acceptGroup: (groupId: number) => Promise<void>
}

/** Loads the review and applies each change a person makes to it; `report` receives failures. */
export function useReview(fetcher: Fetch, report: (error: unknown) => void): ReviewState {
  const review = ref<null | Review>(null)
  // Each response takes the next number, so a response to an older request that arrives later is discarded.
  let latest = 0

  async function apply(call: () => Promise<Review>): Promise<void> {
    const ticket = ++latest
    try {
      const next = await call()
      if (ticket === latest) {
        review.value = next
      }
    } catch (error) {
      report(error)
    }
  }

  async function applyAsset(call: () => Promise<Asset>): Promise<boolean> {
    try {
      const asset = await call()
      latest++
      if (review.value !== null) {
        review.value = {
          ...review.value,
          assets: { ...review.value.assets, [String(asset.id)]: asset },
        }
      }
      return true
    } catch (error) {
      report(error)
      return false
    }
  }

  async function load(): Promise<void> {
    await apply(async () => fetchReview(fetcher))
  }

  return {
    review,
    load,
    async decide(assetId, decision) {
      // The summary and the group's review state change with a decision, so the review reloads.
      if (await applyAsset(async () => putDecision(fetcher, assetId, { decision }))) {
        await load()
      }
    },
    async setTags(assetId, tags) {
      await applyAsset(async () => putTags(fetcher, assetId, { tags }))
    },
    async updateEvent(eventId, body) {
      await apply(async () => putEvent(fetcher, eventId, body))
    },
    async createEvent(body) {
      await apply(async () => createEvent(fetcher, body))
    },
    async mergeEvent(eventId, into) {
      await apply(async () => mergeEvent(fetcher, eventId, { into }))
    },
    async removeEvent(eventId) {
      await apply(async () => deleteEvent(fetcher, eventId))
    },
    async acceptGroup(groupId) {
      await apply(async () => acceptGroup(fetcher, groupId))
    },
  }
}
