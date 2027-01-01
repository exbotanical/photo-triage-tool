// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import GoPanel from '../../../src/components/go/GoPanel.vue'
import { goStatus, result } from '../../support/review'

import type { GoStatus } from '../../../src/api/types'

function panel(status: GoStatus, copied = false) {
  return mount(GoPanel, { props: { status, copied } })
}

function text(wrapper: ReturnType<typeof panel>, test: string): string {
  return wrapper.get(`[data-test="${test}"]`).text()
}

describe('GoPanel', () => {
  it('shows the step and progress of a running Go', () => {
    const wrapper = panel(
      goStatus({ state: 'running', step: 'writing tags', done: 3, total: 8 }),
    )
    const progress = wrapper.get('[data-test="go-progress"]')
    expect({
      step: text(wrapper, 'go-step'),
      count: text(wrapper, 'go-count'),
      value: progress.attributes('value'),
      max: progress.attributes('max'),
    }).toEqual({ step: 'writing tags', count: '3 / 8', value: '3', max: '8' })
  })

  it('shows the error of a failed Go', () => {
    expect(
      text(panel(goStatus({ state: 'failed', error: 'disk full' })), 'go-error'),
    ).toBe('disk full')
  })

  it('shows the result of a finished Go', () => {
    const wrapper = panel(
      goStatus({
        state: 'done',
        result: result({
          filed: 12,
          quarantined: 2,
          tags_written: 10,
          tags_skipped: 2,
          local_only: 1,
          pushes: [
            { target: 'nas:photos', files: 12, bytes: 40_000_000, checked: true },
            { target: 'usb:backup', files: 11, bytes: 38_000_000, checked: false },
          ],
        }),
      }),
    )
    expect({
      counts: [
        'go-filed',
        'go-quarantined',
        'go-tags-written',
        'go-tags-skipped',
        'go-local-only',
      ].map(test => text(wrapper, test)),
      pushes: wrapper.findAll('[data-test="push"]').map(push => push.text()),
      dir: text(wrapper, 'upload-dir'),
      link: ['href', 'target', 'rel'].map(name =>
        wrapper.get('[data-test="photos-link"]').attributes(name),
      ),
    }).toEqual({
      counts: ['12', '2', '10', '2', '1'],
      pushes: [
        'nas:photos12 files, 40.0 MBChecked',
        'usb:backup11 files, 38.0 MBNot checked',
      ],
      dir: '/srv/photos/upload/2024-07-12',
      link: ['https://www.amazon.com/photos', '_blank', 'noopener'],
    })
  })

  it.each([
    ['copy-upload-dir', 'copy'],
    ['mark-uploaded', 'uploaded'],
  ])('%s emits %s', async (control, event) => {
    const wrapper = panel(goStatus({ state: 'done', result: result() }))
    await wrapper.get(`[data-test="${control}"]`).trigger('click')
    expect(wrapper.emitted(event)).toEqual([[]])
  })

  it.each<[string, GoStatus, string]>([
    [
      'a recorded upload',
      goStatus({ state: 'done', result: result({ uploaded: true }) }),
      'uploaded',
    ],
    [
      'nothing staged',
      goStatus({ state: 'done', result: result({ upload_dir: null }) }),
      'nothing-staged',
    ],
  ])('shows %s without the Mark uploaded button', (_case, status, shown) => {
    const wrapper = panel(status)
    expect([
      wrapper.find(`[data-test="${shown}"]`).exists(),
      wrapper.find('[data-test="mark-uploaded"]').exists(),
    ]).toEqual([true, false])
  })

  it('confirms a copied path', () => {
    expect(
      text(panel(goStatus({ state: 'done', result: result() }), true), 'copy-upload-dir'),
    ).toBe('Copied')
  })
})
