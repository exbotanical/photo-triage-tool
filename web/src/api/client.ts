// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { isAsset, isGoStatus, isReview } from './guards'

import type {
  Asset,
  DecisionBody,
  EventBody,
  GoStatus,
  MergeBody,
  NewEventBody,
  Review,
  TagsBody,
} from './types'

/** The subset of `fetch` that the client calls. */
export type Fetch = (input: string, init?: RequestInit) => Promise<Response>

/** A request to the API that failed, answered an error status, or answered an unexpected body. */
export class ApiError extends Error {
  override name = 'ApiError'
}

type Method = 'DELETE' | 'GET' | 'POST' | 'PUT'

export async function fetchReview(fetcher: Fetch): Promise<Review> {
  return request(fetcher, 'GET', '/api/review', undefined, isReview)
}

export async function putDecision(
  fetcher: Fetch,
  assetId: number,
  body: DecisionBody,
): Promise<Asset> {
  return request(fetcher, 'PUT', `/api/assets/${assetId}/decision`, body, isAsset)
}

export async function putTags(
  fetcher: Fetch,
  assetId: number,
  body: TagsBody,
): Promise<Asset> {
  return request(fetcher, 'PUT', `/api/assets/${assetId}/tags`, body, isAsset)
}

export async function putEvent(
  fetcher: Fetch,
  eventId: number,
  body: EventBody,
): Promise<Review> {
  return request(fetcher, 'PUT', `/api/events/${eventId}`, body, isReview)
}

export async function createEvent(fetcher: Fetch, body: NewEventBody): Promise<Review> {
  return request(fetcher, 'POST', '/api/events', body, isReview)
}

export async function mergeEvent(
  fetcher: Fetch,
  eventId: number,
  body: MergeBody,
): Promise<Review> {
  return request(fetcher, 'POST', `/api/events/${eventId}/merge`, body, isReview)
}

export async function deleteEvent(fetcher: Fetch, eventId: number): Promise<Review> {
  return request(fetcher, 'DELETE', `/api/events/${eventId}`, undefined, isReview)
}

export async function acceptGroup(fetcher: Fetch, groupId: number): Promise<Review> {
  return request(fetcher, 'POST', `/api/groups/${groupId}/accept`, undefined, isReview)
}

export async function startGo(fetcher: Fetch): Promise<GoStatus> {
  return request(fetcher, 'POST', '/api/go', undefined, isGoStatus)
}

export async function fetchGo(fetcher: Fetch): Promise<GoStatus> {
  return request(fetcher, 'GET', '/api/go', undefined, isGoStatus)
}

export async function markUploaded(fetcher: Fetch): Promise<GoStatus> {
  return request(fetcher, 'POST', '/api/go/uploaded', undefined, isGoStatus)
}

export function thumbUrl(assetId: number): string {
  return `/api/assets/${assetId}/thumb`
}

export function previewUrl(assetId: number): string {
  return `/api/assets/${assetId}/preview`
}

export function contentUrl(fileId: number): string {
  return `/api/files/${fileId}/content`
}

async function request<T>(
  fetcher: Fetch,
  method: Method,
  path: string,
  body: object | undefined,
  guard: (value: unknown) => value is T,
): Promise<T> {
  const headers: Record<string, string> = { Accept: 'application/json' }
  if (body !== undefined) {
    headers['Content-Type'] = 'application/json'
  }
  const init: RequestInit = { method, headers }
  if (body !== undefined) {
    init.body = JSON.stringify(body)
  }
  const response = await send(fetcher, method, path, init)
  const parsed = await parse(response, method, path)
  if (!guard(parsed)) {
    throw new ApiError(`${method} ${path} answered an unexpected body`)
  }
  return parsed
}

async function send(
  fetcher: Fetch,
  method: Method,
  path: string,
  init: RequestInit,
): Promise<Response> {
  try {
    return await fetcher(path, init)
  } catch (error) {
    throw new ApiError(`${method} ${path} did not reach photo-triage-tool`, {
      cause: error,
    })
  }
}

async function parse(response: Response, method: Method, path: string): Promise<unknown> {
  if (!response.ok) {
    const detail = (await response.text()).trim()
    const suffix = detail === '' ? '' : `: ${detail}`
    throw new ApiError(`${method} ${path} answered ${response.status}${suffix}`)
  }
  try {
    const parsed: unknown = await response.json()
    return parsed
  } catch (error) {
    throw new ApiError(`${method} ${path} answered a body that is not JSON`, {
      cause: error,
    })
  }
}
