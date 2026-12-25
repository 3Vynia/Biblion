import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'

async function openFirst(page: Page, series: string) {
  await page.goto('/dev/mock.html?volumes')
  await visit(page, 'Library', 'Series')
  await page.getByText(series, { exact: true }).first().click()
  await page.locator('.cell .card').first().dblclick()
  return page.getByRole('dialog', { name: /^Reading/ })
}

test('an EPUB goes on to the next volume of its series', async ({ page }) => {
  const reader = await openFirst(page, 'Ink Road')
  await expect(reader).toContainText('Ink Road 1')
  await expect(reader.getByText(/Page \d+ of \d+/)).toBeVisible() // open, not still loading
  await page.keyboard.press('End')
  await expect(reader.locator('.chapter-card.next')).toContainText('Ink Road 2')
  await reader.getByRole('button', { name: 'Continue' }).click()
  await expect(reader.locator('header')).toContainText('Ink Road 2')
})

test('a PDF goes on to the next volume, also by turning past the last page', async ({ page }) => {
  const reader = await openFirst(page, 'Paper Road')
  await expect(reader.locator('.sub')).toHaveText('Page 1 of 5')
  await page.keyboard.press('End')
  const card = reader.locator('.chapter-card.next')
  await expect(card).toContainText('Paper Road 2')
  await page.keyboard.press('ArrowRight')
  await expect(card).toHaveClass(/offered/)
  await page.keyboard.press('ArrowRight')
  await expect(reader.locator('header')).toContainText('Paper Road 2')
})
