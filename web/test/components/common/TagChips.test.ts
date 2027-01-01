// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import TagChips from '../../../src/components/common/TagChips.vue'

function chips(tags: string[]) {
  return mount(TagChips, { props: { tags, label: 'Tags' } })
}

describe('TagChips', () => {
  it.each<[string, string, string[][][] | undefined]>([
    ['a new tag', '  sunset ', [[['beach', 'sunset']]]],
    ['a tag it lists', 'beach', undefined],
    ['a blank tag', '   ', undefined],
  ])('adding %s emits the full list', async (_case, input, expected) => {
    const wrapper = chips(['beach'])
    const field = wrapper.get<HTMLInputElement>('[data-test="add-tag"]')
    await field.setValue(input)
    await field.trigger('keydown', { key: 'Enter' })
    expect([wrapper.emitted('change'), field.element.value]).toEqual([expected, ''])
  })

  it('removing a tag emits the rest', async () => {
    const wrapper = chips(['beach', 'sunset', 'dunes'])
    await wrapper.findAll('[data-test="remove-tag"]')[1]?.trigger('click')
    expect(wrapper.emitted('change')).toEqual([[['beach', 'dunes']]])
  })
})
