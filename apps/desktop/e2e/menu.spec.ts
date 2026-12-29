import { expect, test } from '@playwright/test'
import { visit } from './menu'

test.beforeEach(async ({ page }) => {
  await page.goto('/dev/mock.html')
  await expect(page.getByRole('navigation', { name: 'Sections', exact: true })).toBeVisible()
})

test('each group folds on its own, and stays as it was left', async ({ page }) => {
  const menu = page.getByRole('navigation', { name: 'Sections', exact: true })
  const library = menu.getByRole('button', { name: 'Library' })
  const mine = menu.getByRole('button', { name: 'My reading' })
  await visit(page, 'Library', 'Series')
  await expect(page.getByRole('heading', { name: 'Series', level: 1 })).toBeVisible()
  await expect(menu.locator('[aria-current="page"]')).toContainText('Series')
  // Opening another group leaves this one open, and stays on the same screen.
  await mine.click()
  await expect(mine).toHaveAttribute('aria-expanded', 'true')
  await expect(library).toHaveAttribute('aria-expanded', 'true')
  await expect(page.getByRole('heading', { name: 'Series', level: 1 })).toBeVisible()
  // Pressed again, it only folds.
  await library.click()
  await expect(library).toHaveAttribute('aria-expanded', 'false')
  await expect(page.getByRole('heading', { name: 'Series', level: 1 })).toBeVisible()
  // The groups come back as they were.
  await page.reload()
  await expect(mine).toHaveAttribute('aria-expanded', 'true')
})

test('arriving at a section from elsewhere unfolds its group', async ({ page }) => {
  await page.keyboard.press('Control+2')
  await expect(page.getByRole('navigation', { name: 'Sections', exact: true }).getByRole('button', { name: 'Library' })).toHaveAttribute('aria-expanded', 'true')
})

test('with only icons, a group shows its sections beside it', async ({ page }) => {
  await page.keyboard.press('Control+b')
  await page.getByRole('navigation', { name: 'Sections', exact: true }).getByRole('button', { name: 'Library' }).click()
  await page.getByRole('menuitemcheckbox', { name: 'Authors' }).click()
  await expect(page.getByRole('heading', { name: 'Authors', level: 1 })).toBeVisible()
})

test('a section can be pinned to the menu and taken out', async ({ page }) => {
  const menu = page.getByRole('navigation', { name: 'Sections', exact: true })
  await visit(page, 'Discover', 'Manga')
  const manga = menu.getByRole('button', { name: 'Manga' })
  await manga.click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Pin to the menu' }).click()
  await expect(manga).toHaveCount(2)
  await visit(page, 'Home')
  await manga.last().click()
  await expect(page.getByRole('heading', { name: 'Manga', level: 1 })).toBeVisible()
  await manga.last().click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Unpin from the menu' }).click()
  await expect(manga).toHaveCount(1)
})

test('every section keeps its place, also the services that are off', async ({ page }) => {
  const names = () => page.getByRole('group', { name: 'Discover', exact: true }).getByRole('button').allInnerTexts()
  await visit(page, 'Discover', 'Catalogs')
  const before = await names()
  await page.getByRole('button', { name: 'Turn on catalogs' }).click()
  await expect(page.getByRole('button', { name: 'Turn on catalogs' })).toHaveCount(0)
  expect(await names()).toEqual(before)
  expect(before.map((n) => n.trim())).toEqual(['Free books', 'Free audiobooks', 'Catalogs', 'Manga'])
})

test('downloads are always at hand', async ({ page }) => {
  await page.locator('.sidebar').getByRole('button', { name: 'Downloads' }).click()
  await expect(page.getByRole('heading', { name: 'Downloads', level: 1 })).toBeVisible()
  await expect(page.locator('.sidebar [aria-current="page"]')).toContainText('Downloads')
})
