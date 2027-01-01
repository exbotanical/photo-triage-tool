// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import type { VueWrapper } from '@vue/test-utils'

import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'

import DuplicatesView from '../../../src/components/duplicates/DuplicatesView.vue'
import { asset, day, file, group, review } from '../../support/review'

const subject = review(
  [day('2024-07-11', { asset_ids: [1, 2, 3, 4, 5, 6] })],
  [
    asset({ id: 1, width: 4032, height: 3024, files: [file({ size: 3_000_000 })] }),
    asset({ id: 2, decision: 'quarantine', proposed: 'quarantine' }),
    asset({ id: 3 }),
    asset({ id: 4, decision: 'quarantine' }),
    asset({ id: 5, reviewed: true }),
    asset({ id: 6, reviewed: true, decision: 'quarantine' }),
  ],
  {
    groups: [
      group({ id: 1, asset_ids: [1, 2], keeper_id: 1 }),
      group({ id: 2, kind: 'copy', asset_ids: [3, 4], keeper_id: 3 }),
      group({ id: 3, asset_ids: [5, 6], keeper_id: 5, reviewed: true }),
    ],
  },
)

let mounted: undefined | VueWrapper

function view() {
  const wrapper = mount(DuplicatesView, {
    props: { review: subject, selectedAssetId: null },
    attachTo: document.body,
  })
  mounted = wrapper
  return wrapper
}

async function press(key: string, target: EventTarget = globalThis): Promise<void> {
  target.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }))
  await nextTick()
}

function focusedGroup(wrapper: VueWrapper): string | undefined {
  return wrapper.find('article.focused').attributes('data-test')
}

afterEach(() => {
  mounted?.unmount()
  mounted = undefined
})

describe('DuplicatesView', () => {
  it('shows each unreviewed group as a filmstrip with its keeper, dimensions, and sizes', () => {
    const wrapper = view()
    const strip = wrapper.get('[data-test="group-1"]')
    expect({
      groups: wrapper.findAll('article').map(article => article.attributes('data-test')),
      keeper: strip.find('[data-test="member-1"] [data-test="keeper"]').exists(),
      notKeeper: strip.find('[data-test="member-2"] [data-test="keeper"]').exists(),
      dimensions: strip.get('[data-test="member-1"] [data-test="dimensions"]').text(),
      size: strip.get('[data-test="member-1"] [data-test="size"]').text(),
    }).toEqual({
      groups: ['group-1', 'group-2'],
      keeper: true,
      notKeeper: false,
      dimensions: '4032 × 3024',
      size: '3.0 MB',
    })
  })

  it('shows the reviewed groups once expanded', async () => {
    const wrapper = view()
    await wrapper.get('[data-test="show-reviewed"]').trigger('click')
    expect(
      wrapper.findAll('article').map(article => article.attributes('data-test')),
    ).toEqual(['group-1', 'group-2', 'group-3'])
  })

  it('sets a member decision from its toggle', async () => {
    const wrapper = view()
    await wrapper
      .get('[data-test="member-1"] [data-test="decide-quarantine"]')
      .trigger('click')
    expect(wrapper.emitted('decide')).toEqual([[1, 'quarantine']])
  })

  it('accepts a group from its button', async () => {
    const wrapper = view()
    await wrapper.get('[data-test="group-2"] [data-test="accept"]').trigger('click')
    expect(wrapper.emitted('accept')).toEqual([[2]])
  })

  it.each<[string, string[], string | undefined]>([
    ['no key', [], 'group-1'],
    ['j', ['j'], 'group-2'],
    ['j past the last group', ['j', 'j', 'j'], 'group-2'],
    ['j then k', ['j', 'k'], 'group-1'],
    ['k before the first group', ['k'], 'group-1'],
  ])('focuses the right group after %s', async (_case, keys, expected) => {
    const wrapper = view()
    for (const key of keys) {
      await press(key)
    }
    expect(focusedGroup(wrapper)).toBe(expected)
  })

  it('moves into the reviewed groups once they are expanded', async () => {
    const wrapper = view()
    await wrapper.get('[data-test="show-reviewed"]').trigger('click')
    await press('j')
    await press('j')
    expect(focusedGroup(wrapper)).toBe('group-3')
  })

  it.each([
    ['the first member of the first group', [' '], [[1, 'quarantine']]],
    ['the first member of the next group', ['j', ' '], [[3, 'quarantine']]],
  ])('space toggles %s', async (_case, keys, expected) => {
    const wrapper = view()
    for (const key of keys) {
      await press(key)
    }
    expect(wrapper.emitted('decide')).toEqual(expected)
  })

  it('space toggles the member last picked', async () => {
    const wrapper = view()
    await wrapper.get('[data-test="thumb-4"]').trigger('click')
    await press(' ', document.activeElement ?? globalThis)
    expect([wrapper.emitted('select'), wrapper.emitted('decide')]).toEqual([
      [[4]],
      [[4, 'keep']],
    ])
  })

  it('takes focus from the tab that opened it, so space toggles the first member', async () => {
    const tab = document.createElement('button')
    document.body.append(tab)
    tab.focus()
    const wrapper = view()
    await press(' ', document.activeElement ?? globalThis)
    tab.remove()
    expect(wrapper.emitted('decide')).toEqual([[1, 'quarantine']])
  })

  it('a accepts the focused group', async () => {
    const wrapper = view()
    await press('j')
    await press('a')
    expect(wrapper.emitted('accept')).toEqual([[2]])
  })

  it.each([
    ['typing in a field', 'input'],
    ['pressing space on a button', 'button'],
  ])('ignores keys while %s', async (_case, tag) => {
    const wrapper = view()
    const element = document.createElement(tag)
    document.body.append(element)
    await press(' ', element)
    await press('a', element)
    element.remove()
    expect([wrapper.emitted('decide'), wrapper.emitted('accept')?.length ?? 0]).toEqual([
      undefined,
      tag === 'button' ? 1 : 0,
    ])
  })

  it('ignores keys with a modifier', async () => {
    const wrapper = view()
    globalThis.dispatchEvent(new KeyboardEvent('keydown', { key: 'a', ctrlKey: true }))
    await nextTick()
    expect(wrapper.emitted('accept')).toBeUndefined()
  })

  it('says so when the scan found no groups', () => {
    const wrapper = mount(DuplicatesView, {
      props: { review: review([], []), selectedAssetId: null },
    })
    expect(wrapper.find('[data-test="no-groups"]').exists()).toBe(true)
  })
})
