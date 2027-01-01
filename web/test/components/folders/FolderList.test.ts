// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import FolderList from '../../../src/components/folders/FolderList.vue'
import { day, event, review, sample } from '../../support/review'

import type { Review } from '../../../src/api/types'

function list(subject: Review = sample()) {
  return mount(FolderList, { props: { review: subject, selectedAssetId: null } })
}

const folder = (key: string) => `[data-test="folder-${key}"]`

describe('FolderList', () => {
  it('shows each folder in order with its range, place, path, count, and thumbnails', () => {
    const wrapper = list()
    const sections = wrapper.findAll('section.folder').map(section => ({
      range: section.get('[data-test="range"]').text(),
      place: section.find('[data-test="place"]').text(),
      path: section.get('[data-test="path"]').text(),
      count: section.get('[data-test="count"]').text(),
      thumbs: section.findAll('img').length,
    }))
    expect(sections).toEqual([
      {
        range: '2024-07-11',
        place: 'Lisbon, PT',
        path: '2024/2024-07-11',
        count: '2 assets',
        thumbs: 2,
      },
      {
        range: '2024-07-12 – 2024-07-13',
        place: 'Lisbon, PT',
        path: '2024/2024-07-12_Event-7',
        count: '2 assets',
        thumbs: 2,
      },
      {
        range: '2024-07-14',
        place: 'Lisbon, PT',
        path: '2024/2024-07-14',
        count: '1 asset',
        thumbs: 1,
      },
    ])
  })

  it('marks quarantined assets', () => {
    const wrapper = list()
    expect(
      wrapper
        .findAll('.thumb')
        .map(thumb => thumb.find('[data-test="quarantined"]').exists()),
    ).toEqual([false, true, true, false, false])
  })

  it('renames an event with its tags', async () => {
    const wrapper = list()
    const name = wrapper.get(`${folder('event:7')} [data-test="event-name"]`)
    await name.setValue(' Sintra ')
    expect(wrapper.emitted('updateEvent')).toEqual([
      [7, { name: 'Sintra', tags: ['trip'] }],
    ])
  })

  it('does not rename an event whose name is unchanged', async () => {
    const wrapper = list()
    await wrapper.get(`${folder('event:7')} [data-test="event-name"]`).trigger('change')
    expect(wrapper.emitted('updateEvent')).toBeUndefined()
  })

  it('sets the tags of an event with its name', async () => {
    const wrapper = list()
    const add = wrapper.get(`${folder('event:7')} [data-test="add-tag"]`)
    await add.setValue('hike')
    await add.trigger('keydown', { key: 'Enter' })
    expect(wrapper.emitted('updateEvent')).toEqual([
      [7, { name: 'Event 7', tags: ['trip', 'hike'] }],
    ])
  })

  it.each([
    ['merge-previous', 1],
    ['merge-next', 3],
  ])('%s merges the middle event into event %i', async (action, into) => {
    const wrapper = list(review([event(1), day('2024-07-11'), event(2), event(3)], []))
    await wrapper.get(`${folder('event:2')} [data-test="${action}"]`).trigger('click')
    expect(wrapper.emitted('mergeEvent')).toEqual([[2, into]])
  })

  it('offers no merge for an event without neighbouring events', () => {
    const wrapper = list()
    expect(wrapper.findAll('[data-test^="merge-"]')).toHaveLength(0)
  })

  it('removes an event', async () => {
    const wrapper = list()
    await wrapper.get(`${folder('event:7')} [data-test="remove-event"]`).trigger('click')
    expect(wrapper.emitted('removeEvent')).toEqual([[7]])
  })

  it('creates an event over adjacent days', async () => {
    const wrapper = list(
      review([day('2024-07-11'), day('2024-07-12'), day('2024-07-13')], []),
    )
    await wrapper
      .get(`${folder('day:2024-07-12')} [data-test="select-day"]`)
      .setValue(true)
    await wrapper
      .get(`${folder('day:2024-07-13')} [data-test="select-day"]`)
      .setValue(true)
    const range = [
      wrapper.get('[data-test="new-start"]').text(),
      wrapper.get('[data-test="new-end"]').text(),
    ]
    await wrapper.get('[data-test="new-name"]').setValue('Porto')
    await wrapper.get('[data-test="new-event"]').trigger('submit')
    expect([range, wrapper.emitted('createEvent')]).toEqual([
      ['2024-07-12', '2024-07-13'],
      [[{ name: 'Porto', start: '2024-07-12', end: '2024-07-13' }]],
    ])
  })

  it('refuses days that are not adjacent', async () => {
    const wrapper = list()
    await wrapper
      .get(`${folder('day:2024-07-11')} [data-test="select-day"]`)
      .setValue(true)
    await wrapper
      .get(`${folder('day:2024-07-14')} [data-test="select-day"]`)
      .setValue(true)
    expect([
      wrapper.find('[data-test="not-adjacent"]').exists(),
      wrapper.find('[data-test="create-event"]').exists(),
    ]).toEqual([true, false])
  })

  it('does not create an event without a name', async () => {
    const wrapper = list()
    await wrapper
      .get(`${folder('day:2024-07-11')} [data-test="select-day"]`)
      .setValue(true)
    await wrapper.get('[data-test="new-name"]').setValue('  ')
    await wrapper.get('[data-test="new-event"]').trigger('submit')
    expect(wrapper.emitted('createEvent')).toBeUndefined()
  })

  it.each([
    ['clearing the selection', 'clear'],
    ['unticking the day', 'untick'],
  ])('%s hides the new event form', async (_case, how) => {
    const wrapper = list()
    const tick = wrapper.get(`${folder('day:2024-07-11')} [data-test="select-day"]`)
    await tick.setValue(true)
    await (how === 'clear'
      ? wrapper.get('[data-test="clear-days"]').trigger('click')
      : tick.setValue(false))
    expect(wrapper.find('[data-test="new-event"]').exists()).toBe(false)
  })

  it('drops days that became an event from the selection', async () => {
    const wrapper = list()
    await wrapper
      .get(`${folder('day:2024-07-14')} [data-test="select-day"]`)
      .setValue(true)
    const current = sample()
    await wrapper.setProps({
      review: {
        ...current,
        folders: [
          ...current.folders.slice(0, 2),
          event(8, { start: '2024-07-14', end: '2024-07-14' }),
        ],
      },
    })
    expect(wrapper.find('[data-test="new-event"]').exists()).toBe(false)
  })

  it('selects an asset from its thumbnail', async () => {
    const wrapper = list()
    await wrapper.get('[data-test="thumb-5"]').trigger('click')
    expect(wrapper.emitted('select')).toEqual([[5]])
  })
})
