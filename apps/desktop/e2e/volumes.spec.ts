import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'

// Books read on to their end without anything in the way: going on to the
// next volume is only for comics, manga and manhwa, also in PDF.

async function openFirst(page: Page, series: string) {
  await page.goto('/dev/mock.html?volumes')
  await visit(page, 'Library', 'Series')
  await page.getByText(series, { exact: true }).first().click()
  await page.locator('.cell .card').first().dblclick()
  return page.getByRole('dialog', { name: /^Reading/ })
}

test('an EPUB in a series offers no next volume at its end', async ({ page }) => {
  const reader = await openFirst(page, 'Ink Road')
  await expect(reader.getByText(/Page \d+ of \d+/)).toBeVisible()
  await page.keyboard.press('End')
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowRight')
  await page.waitForTimeout(600)
  await expect(reader.locator('.chapter-card')).toHaveCount(0)
  await expect(reader.locator('header')).toContainText('Ink Road 1')
})

test('a PDF in a series offers no next volume at its end', async ({ page }) => {
  const reader = await openFirst(page, 'Paper Road')
  await expect(reader.locator('.sub')).toHaveText('Page 1 of 5')
  await page.keyboard.press('End')
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowRight')
  await page.waitForTimeout(600)
  await expect(reader.locator('.chapter-card')).toHaveCount(0)
  await expect(reader.locator('header')).toContainText('Paper Road 1')
})

test('a manhwa in PDF goes on to its next chapter', async ({ page }) => {
  const reader = await openFirst(page, 'Tower Road')
  await expect(reader.locator('.sub')).toHaveText('Page 1 of 5')
  await page.keyboard.press('End')
  const card = reader.locator('.chapter-card.next')
  await expect(card).toContainText('Tower Road 2')
  await page.keyboard.press('ArrowRight')
  await expect(card).toHaveClass(/offered/)
  await page.keyboard.press('ArrowRight')
  await expect(reader.locator('header')).toContainText('Tower Road 2')
})
