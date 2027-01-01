// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import FlaggedView from '../../../src/components/flagged/FlaggedView.vue'
import { review, sample } from '../../support/review'

import type { Review } from '../../../src/api/types'

function view(subject: Review = sample()) {
  return mount(FlaggedView, { props: { review: subject, selectedAssetId: null } })
}

function listed(wrapper: ReturnType<typeof view>): (string | undefined)[] {
  return wrapper
    .findAll('[data-test^="flagged-"]')
    .map(item => item.attributes('data-test'))
}

describe('FlaggedView', () => {
  it('lists the unreviewed flagged assets with their flags', () => {
    const wrapper = view()
    expect({
      listed: listed(wrapper),
      flags: wrapper.findAll('[data-test="flag"]').map(flag => flag.text()),
    }).toEqual({ listed: ['flagged-3'], flags: ['Blurry'] })
  })

  it('shows the reviewed flagged assets once expanded', async () => {
    const wrapper = view()
    await wrapper.get('[data-test="show-reviewed"]').trigger('click')
    expect(listed(wrapper)).toEqual(['flagged-3', 'flagged-4'])
  })

  it.each([
    ['decide-keep', 'decide', [[3, 'keep']]],
    ['thumb-3', 'select', [[3]]],
  ])('%s emits %s', async (control, event, expected) => {
    const wrapper = view()
    await wrapper.get(`[data-test="flagged-3"] [data-test="${control}"]`).trigger('click')
    expect(wrapper.emitted(event)).toEqual(expected)
  })

  it('says so when nothing flagged waits for review', () => {
    expect(view(review([], [])).find('[data-test="no-flagged"]').exists()).toBe(true)
  })
})
