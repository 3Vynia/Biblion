import { expect, test } from '@playwright/test'
import { visit } from './menu'

test.beforeEach(async ({ page }) => {
  await page.goto('/dev/mock.html')
})

test('the menu gathers the sections in groups, and opens each where it was left', async ({ page }) => {
  const menu = page.getByRole('navigation', { name: 'Sections', exact: true })
  await expect(menu.getByRole('button')).toHaveCount(7)
  await visit(page, 'Library', 'Series')
  await expect(page.getByRole('heading', { name: 'Series', level: 1 })).toBeVisible()
  await visit(page, 'Notes')
  await expect(page.getByRole('navigation', { name: 'Library', exact: true })).toHaveCount(0)
  await visit(page, 'Library')
  await expect(page.getByRole('heading', { name: 'Series', level: 1 })).toBeVisible()
  // Pressed again from inside, it goes to its first tab.
  await visit(page, 'Library')
  await expect(page.getByRole('heading', { name: 'Books', level: 1 })).toBeVisible()
})

test('a section can be pinned to the menu and taken out', async ({ page }) => {
  const menu = page.getByRole('navigation', { name: 'Sections', exact: true })
  await visit(page, 'Discover', 'Manga')
  const pin = page.getByRole('button', { name: 'Pin “Manga” to the menu' })
  await pin.click()
  await expect(pin).toHaveAttribute('aria-pressed', 'true')
  await expect(menu.locator('[aria-current="page"]')).toHaveText('Manga')
  await visit(page, 'Home')
  await menu.getByRole('button', { name: 'Manga' }).click()
  await expect(page.getByRole('heading', { name: 'Manga', level: 1 })).toBeVisible()
  await pin.click()
  await expect(menu.getByRole('button', { name: 'Manga' })).toHaveCount(0)
  await expect(menu.locator('[aria-current="page"]')).toContainText('Discover')
})

test('services that are off wait at the end of Discover until turned on', async ({ page }) => {
  const tabs = page.getByRole('navigation', { name: 'Discover', exact: true }).getByRole('button')
  await visit(page, 'Discover', 'Downloads')
  await expect(tabs.first()).toContainText('Downloads')
  await visit(page, 'Discover', 'Catalogs')
  await page.getByRole('button', { name: 'Turn on catalogs' }).click()
  await visit(page, 'Discover', 'Downloads')
  await expect(tabs.first()).toContainText('Catalogs')
})
