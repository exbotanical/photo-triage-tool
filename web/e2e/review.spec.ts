// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { expect, test } from './fixtures'

const GO_POLL_INTERVAL_MS = 1000

test.beforeEach(async ({ page }) => {
  await page.clock.install()
  await page.goto('/')
  await expect(page.getByTestId('folders')).toBeVisible()
})

test('shows the folders and keeps Go disabled while items are unreviewed', async ({
  page,
}) => {
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(
    'photo-triage-tool review',
  )
  await expect(page.getByTestId('count-assets')).toHaveText('5')
  await expect(page.locator('section.folder')).toHaveCount(3)
  await expect(page.getByTestId('folder-event:7').getByTestId('event-name')).toHaveValue(
    'Event 7',
  )
  await expect(page.getByTestId('thumb-3').getByTestId('quarantined')).toBeVisible()
  await expect(page.getByTestId('go')).toBeDisabled()
  await page.getByTestId('go-unreviewed').check()
  await expect(page.getByTestId('go')).toBeEnabled()
})

test('reviews a duplicate group from the keyboard', async ({ page }) => {
  await page.getByTestId('tab-duplicates').click()
  await expect(page.getByTestId('group-1')).toHaveClass(/focused/)
  await page.keyboard.press('Space')
  await expect(page.getByTestId('thumb-1').getByTestId('quarantined')).toBeVisible()
  await page.keyboard.press('a')
  await expect(page.getByTestId('count-groups')).toHaveText('0')
  await expect(page.getByTestId('show-reviewed')).toHaveText('Show reviewed groups (1)')
})

test('creates an event from a day and renames it', async ({ page }) => {
  await page.getByTestId('folder-day:2024-07-14').getByTestId('select-day').check()
  await expect(page.getByTestId('new-start')).toHaveText('2024-07-14')
  await page.getByTestId('new-name').fill('Beach')
  await page.getByTestId('create-event').click()
  const created = page.locator('section.folder').nth(2)
  await expect(created.getByTestId('event-name')).toHaveValue('Beach')
  await created.getByTestId('event-name').fill('Cascais')
  await created.getByTestId('event-name').press('Enter')
  await expect(created.getByTestId('event-name')).toHaveValue('Cascais')
})

test('runs Go, shows its result, and records the upload', async ({
  page,
  context,
  api,
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await page.getByTestId('go-unreviewed').check()
  await page.getByTestId('go').click()
  await expect(page.getByTestId('go-confirm-text')).toHaveText(
    'Go files 5 assets: 3 kept and 2 quarantined.',
  )
  await page.getByTestId('go-confirm-yes').click()
  await expect(page.getByTestId('go-count')).toHaveText('0 / 2')
  await page.clock.runFor(GO_POLL_INTERVAL_MS)
  await expect(page.getByTestId('go-count')).toHaveText('1 / 2')
  await page.clock.runFor(GO_POLL_INTERVAL_MS)
  await expect(page.getByTestId('go-filed')).toHaveText('3')
  await expect(page.getByTestId('push')).toHaveText(/nas:photos.*Checked/)
  await page.getByTestId('copy-upload-dir').click()
  await expect(page.getByTestId('copy-upload-dir')).toHaveText('Copied')
  expect(await page.evaluate(async () => navigator.clipboard.readText())).toBe(
    '/srv/photos/upload/2024-07-12',
  )
  await expect(page.getByTestId('photos-link')).toHaveAttribute('target', '_blank')
  await page.getByTestId('mark-uploaded').click()
  await expect(page.getByTestId('uploaded')).toBeVisible()
  expect(new Set(api.writeOrigins)).toEqual(new Set([new URL(page.url()).origin]))
})

test('shows a failed request in a banner until it is dismissed', async ({
  page,
  api,
}) => {
  api.server.failure = 500
  await page.getByTestId('thumb-1').click()
  await page.getByTestId('asset-panel').getByTestId('decide-quarantine').click()
  await expect(page.getByTestId('error-banner')).toBeVisible()
  await page.getByTestId('dismiss-error').click()
  await expect(page.getByTestId('error-banner')).toHaveCount(0)
})
