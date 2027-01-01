// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import AppHeader from '../../../src/components/header/AppHeader.vue'
import { summary } from '../../support/review'

import type { GoState, Summary } from '../../../src/api/types'

describe('AppHeader', () => {
  it('shows the summary counts', () => {
    const wrapper = mount(AppHeader, {
      props: {
        summary: summary({
          assets: 9,
          keep: 7,
          quarantine: 2,
          exact_duplicates: 4,
          undated: 1,
        }),
        goState: 'idle',
      },
    })
    expect(
      ['assets', 'keep', 'quarantine', 'exact', 'undated'].map(key =>
        wrapper.get(`[data-test="count-${key}"]`).text(),
      ),
    ).toEqual(['9', '7', '2', '4', '1'])
  })

  it.each<[string, Partial<Summary>, GoState, boolean, boolean]>([
    ['everything is reviewed', { assets: 3 }, 'idle', false, true],
    ['groups are unreviewed', { assets: 3, groups_unreviewed: 1 }, 'idle', false, false],
    [
      'flagged assets are unreviewed',
      { assets: 3, flagged_unreviewed: 2 },
      'idle',
      false,
      false,
    ],
    [
      'the person goes with unreviewed items',
      { assets: 3, flagged_unreviewed: 2 },
      'idle',
      true,
      true,
    ],
    ['nothing is pending', { assets: 0 }, 'done', false, false],
    ['Go is running', { assets: 3 }, 'running', false, false],
    ['the last Go failed', { assets: 3 }, 'failed', false, true],
  ])('enables Go when %s: %s', async (_case, fields, goState, override, enabled) => {
    const wrapper = mount(AppHeader, { props: { summary: summary(fields), goState } })
    if (override) {
      await wrapper.get('[data-test="go-unreviewed"]').setValue(true)
    }
    await wrapper.get('[data-test="go"]').trigger('click')
    expect(wrapper.emitted('go')?.length ?? 0).toBe(enabled ? 1 : 0)
  })

  it('offers to go with unreviewed items only while some are unreviewed', () => {
    const wrapper = mount(AppHeader, {
      props: { summary: summary({ assets: 3 }), goState: 'idle' },
    })
    expect(wrapper.find('[data-test="go-unreviewed"]').exists()).toBe(false)
  })
})
