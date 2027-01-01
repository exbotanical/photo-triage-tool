// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { VueWrapper } from '@vue/test-utils'

import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import App from '../src/App.vue'
import { GO_POLL_INTERVAL_MS } from '../src/lib/go/useGo'

import { FakeClipboard } from './support/clipboard'
import { goStatus, result, review, sample, summary } from './support/review'
import { FakeServer } from './support/server'

async function mountApp(server = new FakeServer(), clipboard = new FakeClipboard()) {
  const wrapper = mount(App, { props: { fetcher: server.fetch, clipboard } })
  await flushPromises()
  return wrapper
}

function exists(wrapper: VueWrapper, test: string): boolean {
  return wrapper.find(`[data-test="${test}"]`).exists()
}

async function click(wrapper: VueWrapper, test: string): Promise<void> {
  await wrapper.get(`[data-test="${test}"]`).trigger('click')
  await flushPromises()
}

async function confirmGo(wrapper: VueWrapper): Promise<void> {
  await wrapper.get('[data-test="go-unreviewed"]').setValue(true)
  await click(wrapper, 'go')
  await click(wrapper, 'go-confirm-yes')
}

describe('App', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('shows the folders view by default', async () => {
    const wrapper = await mountApp()
    expect({
      folders: wrapper.findAll('section.folder').length,
      count: wrapper.get('[data-test="count-assets"]').text(),
      empty: exists(wrapper, 'empty'),
    }).toEqual({ folders: 3, count: '5', empty: false })
  })

  it.each([
    ['tab-duplicates', 'duplicates'],
    ['tab-flagged', 'flagged'],
    ['tab-folders', 'folders'],
  ])('%s shows the %s view', async (tab, view) => {
    const wrapper = await mountApp()
    await click(wrapper, tab)
    expect(
      ['folders', 'duplicates', 'flagged'].filter(name => exists(wrapper, name)),
    ).toEqual([view])
  })

  it('tells the person to scan when nothing is pending', async () => {
    const wrapper = await mountApp(new FakeServer(review([], [])))
    expect([exists(wrapper, 'empty'), exists(wrapper, 'folders')]).toEqual([true, false])
  })

  it('shows a failed request in a banner until it is dismissed', async () => {
    const server = new FakeServer()
    server.failure = 500
    const wrapper = await mountApp(server)
    const shown = exists(wrapper, 'error-banner')
    await click(wrapper, 'dismiss-error')
    expect([shown, exists(wrapper, 'error-banner')]).toEqual([true, false])
  })

  it('opens the selected asset, applies its decision, and closes it', async () => {
    const wrapper = await mountApp()
    await click(wrapper, 'thumb-1')
    const opened = wrapper.get('[data-test="asset-panel"]').attributes('aria-label')
    await click(wrapper, 'asset-panel"] [data-test="decide-quarantine')
    const marked = exists(wrapper, 'thumb-1"] [data-test="quarantined')
    const quarantine = wrapper.get('[data-test="count-quarantine"]').text()
    await click(wrapper, 'close-panel')
    expect({ opened, marked, quarantine, open: exists(wrapper, 'asset-panel') }).toEqual({
      opened: 'Asset 1',
      marked: true,
      quarantine: '3',
      open: false,
    })
  })

  it('edits the manual tags of the selected asset', async () => {
    const server = new FakeServer()
    const wrapper = await mountApp(server)
    await click(wrapper, 'thumb-1')
    await click(wrapper, 'asset-panel"] [data-test="remove-tag')
    expect(server.asset(1)?.tags).toEqual([])
  })

  it('applies the event changes the server answers', async () => {
    const server = new FakeServer()
    const wrapper = await mountApp(server)
    await click(wrapper, 'folder-event:7"] [data-test="remove-event')
    expect(wrapper.findAll('[data-test="event-name"]')).toHaveLength(0)
  })

  it('accepts a group from the duplicates view', async () => {
    const wrapper = await mountApp()
    await click(wrapper, 'tab-duplicates')
    await click(wrapper, 'accept')
    expect(wrapper.get('[data-test="count-groups"]').text()).toBe('0')
  })

  it('asks before Go with the counts to keep and quarantine', async () => {
    const server = new FakeServer()
    const wrapper = await mountApp(server)
    await wrapper.get('[data-test="go-unreviewed"]').setValue(true)
    await click(wrapper, 'go')
    const question = wrapper.get('[data-test="go-confirm-text"]').text()
    await click(wrapper, 'go-confirm-no')
    expect([question, exists(wrapper, 'go-confirm'), server.review.go.state]).toEqual([
      'Go files 5 assets: 3 kept and 2 quarantined.',
      false,
      'idle',
    ])
  })

  it('shows the progress of Go, then its result', async () => {
    const server = new FakeServer()
    server.goSteps = 3
    const wrapper = await mountApp(server)
    await confirmGo(wrapper)
    const running = {
      count: wrapper.get('[data-test="go-count"]').text(),
      views: exists(wrapper, 'folders'),
    }
    await vi.advanceTimersByTimeAsync(GO_POLL_INTERVAL_MS)
    const progressed = wrapper.get('[data-test="go-count"]').text()
    await vi.advanceTimersByTimeAsync(2 * GO_POLL_INTERVAL_MS)
    await flushPromises()
    expect({
      running,
      progressed,
      filed: wrapper.get('[data-test="go-filed"]').text(),
      assets: wrapper.get('[data-test="count-assets"]').text(),
      empty: exists(wrapper, 'empty'),
    }).toEqual({
      running: { count: '0 / 3', views: false },
      progressed: '1 / 3',
      filed: '3',
      assets: '0',
      empty: false,
    })
  })

  it('copies the upload folder and records the upload', async () => {
    const server = new FakeServer(
      review([], [], {
        summary: summary(),
        go: goStatus({ state: 'done', result: result() }),
      }),
    )
    const clipboard = new FakeClipboard()
    const wrapper = await mountApp(server, clipboard)
    await click(wrapper, 'copy-upload-dir')
    const copied = wrapper.get('[data-test="copy-upload-dir"]').text()
    await click(wrapper, 'mark-uploaded')
    expect({
      written: clipboard.written,
      copied,
      uploaded: exists(wrapper, 'uploaded'),
    }).toEqual({
      written: ['/srv/photos/upload/2024-07-12'],
      copied: 'Copied',
      uploaded: true,
    })
  })

  it('reports a copy that the browser refuses', async () => {
    const server = new FakeServer(
      review([], [], { go: goStatus({ state: 'done', result: result() }) }),
    )
    const clipboard = new FakeClipboard()
    clipboard.denied = true
    const wrapper = await mountApp(server, clipboard)
    await click(wrapper, 'copy-upload-dir')
    expect(exists(wrapper, 'error-banner')).toBe(true)
  })

  it('shows the error of a failed Go and keeps the views', async () => {
    const server = new FakeServer()
    server.goSteps = 1
    server.goFails = true
    const wrapper = await mountApp(server)
    await confirmGo(wrapper)
    await vi.advanceTimersByTimeAsync(GO_POLL_INTERVAL_MS)
    await flushPromises()
    expect([
      wrapper.get('[data-test="go-error"]').text(),
      exists(wrapper, 'folders'),
    ]).toEqual(['disk full', true])
  })

  it('resumes polling a Go that was running when the page loaded', async () => {
    const server = new FakeServer({
      ...sample(),
      go: goStatus({ state: 'running', step: 'filing', total: 1 }),
    })
    const wrapper = await mountApp(server)
    await vi.advanceTimersByTimeAsync(GO_POLL_INTERVAL_MS)
    await flushPromises()
    expect(exists(wrapper, 'go-filed')).toBe(true)
  })
})
