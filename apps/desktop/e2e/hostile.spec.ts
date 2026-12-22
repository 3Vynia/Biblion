// A book cannot run code or reach the internet: the reader keeps the app's
// own content policy, as the real app does. The book (dev/fixtures/
// hostile.epub, made by make_hostile_epub.py) only tries to set a mark.
import { readFileSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'

const conf = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'))
// The policy of the installed app, plus what the test server needs to load.
const POLICY = `${conf.app.security.csp}; connect-src 'self' ws://localhost:1430 blob: data:`.replace(/connect-src [^;]*; (.*connect-src)/, '$1')

async function openHostileBook(page: Page, policy: boolean) {
  // What gets past the policy reaches the network, and this route.
  const outside: string[] = []
  await page.route(/tracker\.example/, (r) => {
    outside.push(r.request().url())
    return r.abort()
  })
  await page.route(/\/dev\/fixtures\/sample\.epub/, (r) => r.fulfill({ path: 'dev/fixtures/hostile.epub', contentType: 'application/epub+zip' }))
  if (policy)
    await page.route(/\/dev\/mock\.html/, async (r) => {
      const res = await r.fetch()
      await r.fulfill({ response: res, headers: { ...res.headers(), 'content-security-policy': POLICY } })
    })
  await page.goto('/dev/mock.html')
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().dblclick()
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible()
  // Wait for the page of the book to be there.
  await expect.poll(async () => {
    for (const f of page.frames()) if (f.url().startsWith('blob:') && (await f.locator('#trap').count().catch(() => 0))) return true
    return false
  }).toBe(true)
  await page.waitForTimeout(1500)
  return outside
}

// A frame that is gone or stuck answers nothing, quickly.
const marks = (page: Page) =>
  Promise.all(
    page.frames().map((f) =>
      Promise.race([f.evaluate(() => (window as unknown as { __hostile?: string }).__hostile ?? null).catch(() => null), new Promise<null>((r) => setTimeout(() => r(null), 2000))]),
    ),
  )

test('a book cannot run its scripts or reach the internet', async ({ page }) => {
  const outside = await openHostileBook(page, true)
  // Clicking its javascript: link does nothing either.
  for (const f of page.frames()) if (f.url().startsWith('blob:')) await f.locator('#trap').evaluate((a: HTMLElement) => a.click()).catch(() => {})
  await page.waitForTimeout(500)
  expect((await marks(page)).filter(Boolean)).toEqual([])
  expect(outside).toEqual([])
})
