// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'

import { GO_POLL_INTERVAL_MS, useGo } from '../../../src/lib/go/useGo'
import { goStatus } from '../../support/review'
import { FakeServer } from '../../support/server'

function setUp(server = new FakeServer()) {
  const reported: unknown[] = []
  let settled = 0
  const scope = effectScope()
  const control = scope.run(() =>
    useGo(
      server.fetch,
      error => reported.push(error),
      () => {
        settled++
      },
    ),
  )
  if (control === undefined) {
    throw new Error('the scope did not run')
  }
  return { server, scope, control, reported, settledCount: () => settled }
}

describe('useGo', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('polls a running Go until it is done, then reports it settled once', async () => {
    const { control, settledCount } = setUp()
    await control.start()
    const started = control.status.value?.state
    await vi.advanceTimersByTimeAsync(GO_POLL_INTERVAL_MS)
    const halfway = control.status.value?.done
    await vi.advanceTimersByTimeAsync(5 * GO_POLL_INTERVAL_MS)
    expect({
      started,
      halfway,
      state: control.status.value?.state,
      settled: settledCount(),
    }).toEqual({ started: 'running', halfway: 1, state: 'done', settled: 1 })
  })

  it('reports a Go that fails', async () => {
    const server = new FakeServer()
    server.goFails = true
    const { control } = setUp(server)
    await control.start()
    await vi.advanceTimersByTimeAsync(5 * GO_POLL_INTERVAL_MS)
    expect([control.status.value?.state, control.status.value?.error]).toEqual([
      'failed',
      'disk full',
    ])
  })

  it('keeps polling after a poll fails', async () => {
    const { server, control, reported } = setUp()
    await control.start()
    server.failure = 500
    await vi.advanceTimersByTimeAsync(GO_POLL_INTERVAL_MS)
    server.failure = null
    await vi.advanceTimersByTimeAsync(5 * GO_POLL_INTERVAL_MS)
    expect([reported.length, control.status.value?.state]).toEqual([1, 'done'])
  })

  it('reports a start that the server refuses', async () => {
    const { server, control, reported } = setUp()
    server.failure = 409
    await control.start()
    expect([reported.length, control.status.value]).toEqual([1, null])
  })

  it('polls a running Go that another response reports', async () => {
    const { server, control } = setUp()
    server.review = { ...server.review, go: goStatus({ state: 'running', total: 1 }) }
    control.track(server.review.go)
    await vi.advanceTimersByTimeAsync(GO_POLL_INTERVAL_MS)
    expect(control.status.value?.state).toBe('done')
  })

  it('records the finished upload', async () => {
    const { control } = setUp()
    await control.start()
    await vi.advanceTimersByTimeAsync(5 * GO_POLL_INTERVAL_MS)
    await control.markUploaded()
    expect(control.status.value?.result?.uploaded).toBe(true)
  })

  it('stops polling once its scope ends', async () => {
    const { scope, control } = setUp()
    await control.start()
    scope.stop()
    await vi.advanceTimersByTimeAsync(5 * GO_POLL_INTERVAL_MS)
    expect(control.status.value?.state).toBe('running')
  })
})
