// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { Buffer } from 'node:buffer'

import { test as base } from '@playwright/test'

import { FakeServer } from '../test/support/server'

import type { Page, Route } from '@playwright/test'

// A PNG of one pixel.
const PIXEL = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNoAAAAggCBd81ytgAAAABJRU5ErkJggg==',
  'base64',
)

/** The API of photo-triage-tool, answered in the page through `page.route` by an in-memory server. */
export class FakeApi {
  readonly server = new FakeServer()
  /** The Origin header of each write request that the page sent. */
  readonly writeOrigins: (string | undefined)[] = []

  async install(page: Page): Promise<void> {
    // Playwright tries the route registered last first, so the media routes answer before the API.
    await page.route('**/api/**', async route => this.answer(route))
    await page.route(/\/api\/assets\/\d+\/(?:preview|thumb)$/, async route =>
      route.fulfill({ body: PIXEL, contentType: 'image/png' }),
    )
    await page.route(/\/api\/files\/\d+\/content$/, async route =>
      route.fulfill({ status: 404 }),
    )
  }

  private async answer(route: Route): Promise<void> {
    const request = route.request()
    const method = request.method()
    if (method !== 'GET') {
      this.writeOrigins.push(request.headers().origin)
    }
    const body = request.postData()
    const response = await this.server.fetch(new URL(request.url()).pathname, {
      method,
      ...(body === null ? {} : { body }),
    })
    await route.fulfill({
      status: response.status,
      contentType: response.headers.get('Content-Type') ?? 'text/plain',
      body: await response.text(),
    })
  }
}

export const test = base.extend<{ api: FakeApi }>({
  // Every page answers the API from the fake, whether or not a test reads it.
  api: [
    async ({ page }, use) => {
      const api = new FakeApi()
      await api.install(page)
      await use(api)
    },
    { auto: true },
  ],
})

export { expect } from '@playwright/test'
