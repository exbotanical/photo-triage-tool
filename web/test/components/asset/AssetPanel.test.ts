// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import AssetPanel from '../../../src/components/asset/AssetPanel.vue'
import { asset, file } from '../../support/review'

import type { Asset } from '../../../src/api/types'

function panel(subject: Asset) {
  return mount(AssetPanel, { props: { asset: subject } })
}

function srcOf(wrapper: ReturnType<typeof panel>, test: string): null | string {
  const element = wrapper.find(`[data-test="${test}"]`)
  return element.exists() ? (element.attributes('src') ?? null) : null
}

describe('AssetPanel', () => {
  it.each<[string, Asset, null | string, null | string]>([
    ['a photo', asset({ id: 1 }), '/api/assets/1/preview', null],
    [
      'a video',
      asset({ id: 2, kind: 'video', files: [file({ id: 20 })] }),
      null,
      '/api/files/20/content',
    ],
    [
      'a live photo',
      asset({
        id: 3,
        kind: 'live',
        files: [file({ id: 30 }), file({ id: 31, role: 'live_video' })],
      }),
      null,
      '/api/files/31/content',
    ],
  ])('shows %s as its preview or video', (_case, subject, preview, video) => {
    const wrapper = panel(subject)
    expect([srcOf(wrapper, 'preview'), srcOf(wrapper, 'video')]).toEqual([preview, video])
  })

  it('shows the capture, owner, place, flags, and files', () => {
    const wrapper = panel(
      asset({
        capture: '2024-07-12T14:03:22',
        confidence: 'medium',
        place: null,
        flags: ['pocket', 'black'],
        files: [file({ id: 7, name: 'IMG_7.HEIC', size: 2_400_000 })],
      }),
    )
    expect({
      capture: wrapper.get('[data-test="capture"]').text(),
      owner: wrapper.get('[data-test="owner"]').text(),
      place: wrapper.get('[data-test="place"]').text(),
      flags: wrapper.get('[data-test="flags"]').text(),
      file: wrapper.get('[data-test="file"]').text(),
      open: wrapper.get('[data-test="file"] a').attributes('href'),
    }).toEqual({
      capture: '2024-07-12 14:03:22 (medium confidence)',
      owner: 'ana',
      place: 'Unknown',
      flags: 'Pocket shot, Black frame',
      file: 'IMG_7.HEICprimary, 2.4 MB',
      open: '/api/files/7/content',
    })
  })

  it('edits only the manual tags and shows the others', async () => {
    const wrapper = panel(
      asset({
        id: 4,
        tags: [
          { tag: 'beach', source: 'manual' },
          { tag: 'Ana', source: 'google_people' },
          { tag: 'sea', source: 'ml' },
        ],
      }),
    )
    const editable = wrapper.findAll('[data-test="tag"]').map(tag => tag.text())
    await wrapper.get('[data-test="remove-tag"]').trigger('click')
    expect({
      editable,
      derived: wrapper.findAll('[data-test="derived-tag"]').map(tag => tag.text()),
      emitted: wrapper.emitted('tags'),
    }).toEqual({
      editable: ['beach ×'],
      derived: ['Ana Google people', 'sea ML'],
      emitted: [[4, []]],
    })
  })

  it('sets the decision and closes', async () => {
    const wrapper = panel(asset({ id: 5 }))
    await wrapper.get('[data-test="decide-quarantine"]').trigger('click')
    await wrapper.get('[data-test="decide-keep"]').trigger('click')
    await wrapper.get('[data-test="close-panel"]').trigger('click')
    expect([wrapper.emitted('decide'), wrapper.emitted('close')?.length]).toEqual([
      [[5, 'quarantine']],
      1,
    ])
  })
})
