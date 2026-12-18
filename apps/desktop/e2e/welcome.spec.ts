import { expect, test } from '@playwright/test'

test('the first start makes the Biblion folder', async ({ page }) => {
  await page.goto('/dev/mock.html?firstrun')
  const welcome = page.getByRole('dialog', { name: 'Welcome to Biblion' })
  await expect(welcome).toContainText('/home/ana/Biblion')
  for (const name of ['Books', 'Audiobooks', 'Manga', 'Data']) await expect(welcome.getByText(name, { exact: true })).toBeVisible()
  await welcome.getByRole('button', { name: 'Create the Biblion folder' }).click()
  // Biblion starts again with its folder: no welcome any more.
  await expect(page.getByRole('dialog', { name: 'Welcome to Biblion' })).toHaveCount(0, { timeout: 10_000 })
  await expect(page.getByRole('button', { name: 'Home', exact: true })).toBeVisible()
})

test('later starts go straight to the library', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await expect(page.getByRole('button', { name: 'Home', exact: true })).toBeVisible()
  await expect(page.getByRole('dialog', { name: 'Welcome to Biblion' })).toHaveCount(0)
})
