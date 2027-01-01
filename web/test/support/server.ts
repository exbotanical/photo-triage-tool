// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { goStatus, result, sample } from './review'

import type { Fetch } from '../../src/api/client'
import type {
  Asset,
  Decision,
  Folder,
  GoStatus,
  Review,
  Summary,
  Tag,
} from '../../src/api/types'

type Fields = Partial<Record<string, unknown>>

type Handler = (match: string[], body: Fields) => Response

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

function isFields(value: unknown): value is Fields {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isDecision(value: unknown): value is Decision {
  return value === 'keep' || value === 'quarantine'
}

function isStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every(item => typeof item === 'string')
}

/** An in-memory photo-triage-tool that answers the review API as the Rust server does. */
export class FakeServer {
  review: Review
  /** The status that every request answers while set. */
  failure: null | number = null
  /** Whether requests fail before they reach the server. */
  unreachable = false
  /** How many polls of a running Go it takes to finish. */
  goSteps = 2
  /** Whether a running Go fails instead of finishing. */
  goFails = false
  /** While set, a GET of the review answers the review as it was when it arrived, once the promise resolves. */
  hold: null | Promise<void> = null

  private readonly routes: [string, RegExp, Handler][] = [
    ['GET', /^\/api\/review$/, () => json(this.review)],
    [
      'PUT',
      /^\/api\/assets\/(\d+)\/decision$/,
      (match, body) => this.decide(match, body),
    ],
    ['PUT', /^\/api\/assets\/(\d+)\/tags$/, (match, body) => this.tag(match, body)],
    ['PUT', /^\/api\/events\/(\d+)$/, (match, body) => this.updateEvent(match, body)],
    ['POST', /^\/api\/events$/, (_match, body) => this.createEvent(body)],
    ['POST', /^\/api\/events\/(\d+)\/merge$/, (match, body) => this.merge(match, body)],
    ['DELETE', /^\/api\/events\/(\d+)$/, match => this.removeEvent(match)],
    ['POST', /^\/api\/groups\/(\d+)\/accept$/, match => this.accept(match)],
    ['POST', /^\/api\/go$/, () => this.startGo()],
    ['GET', /^\/api\/go$/, () => this.pollGo()],
    ['POST', /^\/api\/go\/uploaded$/, () => this.markUploaded()],
  ]

  constructor(review: Review = sample()) {
    this.review = review
  }

  fetch: Fetch = async (input, init) => {
    if (this.unreachable) {
      throw new TypeError('Failed to fetch')
    }
    if (this.failure !== null) {
      return new Response('failure', { status: this.failure })
    }
    const method = init?.method ?? 'GET'
    const body: unknown = typeof init?.body === 'string' ? JSON.parse(init.body) : {}
    for (const [routeMethod, pattern, handler] of this.routes) {
      const match = pattern.exec(input)
      if (match !== null && routeMethod === method) {
        const response = handler([...match], isFields(body) ? body : {})
        await (input === '/api/review' ? this.hold : null)
        return response
      }
    }
    return new Response('', { status: 404 })
  }

  asset(id: number): Asset | undefined {
    return this.review.assets[String(id)]
  }

  private decide(match: string[], body: Fields): Response {
    const target = this.asset(Number(match[1]))
    if (target === undefined || !isDecision(body.decision)) {
      return new Response('', { status: target === undefined ? 404 : 422 })
    }
    const updated = this.replace({ ...target, decision: body.decision, reviewed: true })
    return json(updated)
  }

  private tag(match: string[], body: Fields): Response {
    const target = this.asset(Number(match[1]))
    if (target === undefined || !isStrings(body.tags)) {
      return new Response('', { status: target === undefined ? 404 : 422 })
    }
    const derived = target.tags.filter(tag => tag.source !== 'manual')
    const manual: Tag[] = body.tags.map(tag => ({ tag, source: 'manual' }))
    return json(this.replace({ ...target, tags: [...manual, ...derived] }))
  }

  private updateEvent(match: string[], body: Fields): Response {
    const id = Number(match[1])
    const { name, tags } = body
    return typeof name === 'string' && isStrings(tags)
      ? this.withFolders(
          this.review.folders.map((folder): Folder =>
            folder.event_id === id ? { ...folder, name, tags } : folder,
          ),
        )
      : new Response('', { status: 422 })
  }

  private createEvent(body: Fields): Response {
    const { name, start, end } = body
    if (
      typeof name !== 'string' ||
      typeof start !== 'string' ||
      typeof end !== 'string'
    ) {
      return new Response('', { status: 422 })
    }
    const inRange = (folder: Folder): boolean =>
      folder.kind === 'day' &&
      folder.start !== null &&
      folder.start >= start &&
      folder.start <= end
    const days = this.review.folders.filter(folder => inRange(folder))
    const first = this.review.folders.findIndex(folder => inRange(folder))
    if (first === -1) {
      return new Response('', { status: 422 })
    }
    const id = 100 + this.review.folders.length
    const created: Folder = {
      key: `event:${id}`,
      kind: 'event',
      event_id: id,
      name,
      proposed_name: '',
      start,
      end,
      place: null,
      tags: [],
      asset_ids: days.flatMap(folder => folder.asset_ids),
      path: `2024/${start}_${name}`,
    }
    const rest = this.review.folders.filter(folder => !inRange(folder))
    return this.withFolders([...rest.slice(0, first), created, ...rest.slice(first)])
  }

  private merge(match: string[], body: Fields): Response {
    const id = Number(match[1])
    const source = this.review.folders.find(folder => folder.event_id === id)
    if (source === undefined || typeof body.into !== 'number') {
      return new Response('', { status: 422 })
    }
    const { into } = body
    return this.withFolders(
      this.review.folders
        .filter(folder => folder !== source)
        .map(folder =>
          folder.event_id === into
            ? { ...folder, asset_ids: [...folder.asset_ids, ...source.asset_ids] }
            : folder,
        ),
    )
  }

  private removeEvent(match: string[]): Response {
    const id = Number(match[1])
    return this.withFolders(
      this.review.folders.map((folder): Folder =>
        folder.event_id === id
          ? {
              ...folder,
              key: `day:${folder.start}`,
              kind: 'day',
              event_id: null,
              name: '',
            }
          : folder,
      ),
    )
  }

  private accept(match: string[]): Response {
    const id = Number(match[1])
    const target = this.review.groups.find(group => group.id === id)
    if (target === undefined) {
      return new Response('', { status: 404 })
    }
    for (const member of target.asset_ids) {
      const current = this.asset(member)
      if (current !== undefined) {
        this.replace({ ...current, decision: current.proposed, reviewed: true })
      }
    }
    this.review = {
      ...this.review,
      groups: this.review.groups.map(group =>
        group.id === id ? { ...group, reviewed: true } : group,
      ),
    }
    this.review = { ...this.review, summary: this.summarize() }
    return json(this.review)
  }

  private startGo(): Response {
    return this.review.go.state === 'running' || this.review.summary.assets === 0
      ? new Response('', { status: 409 })
      : json(
          this.setGo(goStatus({ state: 'running', step: 'filing', total: this.goSteps })),
        )
  }

  private pollGo(): Response {
    const current = this.review.go
    if (current.state !== 'running') {
      return json(current)
    }
    const done = current.done + 1
    if (done < current.total) {
      return json(this.setGo({ ...current, done }))
    }
    if (this.goFails) {
      return json(this.setGo({ ...current, state: 'failed', error: 'disk full' }))
    }
    this.review = {
      ...this.review,
      folders: [],
      assets: {},
      groups: [],
      summary: { ...this.review.summary, assets: 0, keep: 0, quarantine: 0 },
    }
    return json(this.setGo({ ...current, done, state: 'done', result: result() }))
  }

  private markUploaded(): Response {
    const current = this.review.go
    return current.result === null
      ? new Response('', { status: 409 })
      : json(this.setGo({ ...current, result: { ...current.result, uploaded: true } }))
  }

  private setGo(go: GoStatus): GoStatus {
    this.review = { ...this.review, go }
    return go
  }

  private replace(updated: Asset): Asset {
    this.review = {
      ...this.review,
      assets: { ...this.review.assets, [String(updated.id)]: updated },
    }
    this.review = { ...this.review, summary: this.summarize() }
    return updated
  }

  private withFolders(folders: Folder[]): Response {
    this.review = { ...this.review, folders }
    return json(this.review)
  }

  private summarize(): Summary {
    const assets = Object.values(this.review.assets)
    return {
      ...this.review.summary,
      keep: assets.filter(item => item.decision === 'keep').length,
      quarantine: assets.filter(item => item.decision === 'quarantine').length,
      groups_unreviewed: this.review.groups.filter(group => !group.reviewed).length,
      flagged_unreviewed: assets.filter(item => item.flags.length > 0 && !item.reviewed)
        .length,
    }
  }
}
