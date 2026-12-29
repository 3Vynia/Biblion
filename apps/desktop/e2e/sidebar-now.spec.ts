import { expect, test } from '@playwright/test'

// Home has its own big card for this book; any other screen shows it in the menu.
async function toBooks(page: import('@playwright/test').Page) {
  await page.goto('/dev/mock.html')
  await expect(page.getByText('Pick up where you left off')).toBeVisible()
  await expect(page.locator('.sidebar .now')).toHaveCount(0)
  await page.keyboard.press('Control+2')
}

test('the menu shows the book being read and opens it', async ({ page }) => {
  await toBooks(page)
  const card = page.locator('.sidebar .now')
  await expect(card).toContainText('Continue reading')
  const title = (await card.locator('.title').textContent())!.trim()
  await card.click()
  await expect(page.locator('.reader, [class*="reader"]').first()).toBeVisible()
  expect(title.length).toBeGreaterThan(0)
})

test('the card fits when the menu is folded to icons', async ({ page }) => {
  await toBooks(page)
  await page.keyboard.press('Control+b')
  const card = page.locator('.sidebar .now')
  await expect(card).toBeVisible()
  await page.waitForTimeout(500)
  expect((await card.boundingBox())!.width).toBeLessThanOrEqual(52)
})
