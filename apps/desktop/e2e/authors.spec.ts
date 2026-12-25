import { expect, test } from '@playwright/test'
import { visit } from './menu'

const SHOTS = '/tmp/claude-1000/s/067543957869/scratchpad'

async function openAuthor(page: import('@playwright/test').Page, query = '') {
  await page.goto(`/dev/mock.html${query}`)
  await visit(page, 'Library', 'Authors')
  await page.locator('.entry').first().click()
}

test('an author page offers the photo and biography, asking first', async ({ page }) => {
  await openAuthor(page)
  await page.getByRole('button', { name: 'Show photo and biography' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Show', exact: true }).click()
  await expect(page.locator('.hero img')).toBeVisible()
  await expect(page.getByText('Text from Wikipedia, CC BY-SA 4.0.')).toBeVisible()
})

test('the photo and biography fill the width, and can be refused', async ({ page }) => {
  for (const width of [1920, 1000]) {
    await page.setViewportSize({ width, height: 1000 })
    await openAuthor(page, '?authors')
    await expect(page.locator('.hero img')).toBeVisible()
    if (process.env.SHOTS) await page.screenshot({ path: `${SHOTS}/hero-${width}.png` })
  }
  await page.getByRole('button', { name: 'Read more' }).click()
  await expect(page.getByRole('button', { name: 'Show less' })).toBeVisible()
  await page.getByRole('button', { name: 'Not this author', exact: true }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Not this author' }).click()
  await expect(page.locator('.hero')).toHaveCount(0)
  // A refusal made by mistake can be undone.
  await page.getByRole('button', { name: 'Search again for a photo and biography' }).click()
  await expect(page.locator('.hero img')).toBeVisible()
})
