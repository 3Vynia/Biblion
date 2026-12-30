import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'

test.beforeEach(async ({ page }) => {
  await page.goto('/dev/mock.html')
})

async function createCollection(page: Page, name: string) {
  await visit(page, 'Library', 'Collections')
  await page.getByRole('button', { name: 'New collection' }).click()
  await page.getByPlaceholder('Collection name').fill(name)
  await page.getByRole('button', { name: 'Create' }).click()
  await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible()
}

test('renaming a collection asks for the name and then for confirmation', async ({ page }) => {
  await createCollection(page, 'Sci-fi')
  await page.getByRole('button', { name: 'Rename collection' }).click()
  await page.getByLabel('New name').fill('Science fiction')
  await page.getByRole('button', { name: 'Continue', exact: true }).click()
  const dialog = page.getByRole('alertdialog')
  await expect(dialog).toContainText('“Sci-fi” will be renamed to “Science fiction”')

  // Cancelling keeps the old name.
  await dialog.getByRole('button', { name: 'Cancel' }).click()
  await expect(page.getByRole('heading', { name: 'Sci-fi', level: 1 })).toBeVisible()

  await page.getByRole('button', { name: 'Rename collection' }).click()
  await page.getByLabel('New name').fill('Science fiction')
  await page.getByRole('button', { name: 'Continue', exact: true }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Rename' }).click()
  await expect(page.getByRole('heading', { name: 'Science fiction', level: 1 })).toBeVisible()
})

test('deleting a collection needs confirmation and keeps the books', async ({ page }) => {
  await createCollection(page, 'Temporary')
  await page.getByRole('button', { name: 'Delete collection' }).click()
  const dialog = page.getByRole('alertdialog')
  await expect(dialog).toContainText("can't be undone")
  await page.keyboard.press('Escape')
  await expect(page.getByRole('heading', { name: 'Temporary', level: 1 })).toBeVisible()

  await page.getByRole('button', { name: 'Delete collection' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Delete collection' }).click()
  await expect(page.getByRole('heading', { name: 'Collections', level: 1 })).toBeVisible()
  await expect(page.getByRole('button', { name: /Temporary/ })).toHaveCount(0)
  await visit(page, 'Library', 'Books')
  await expect(page.locator('.books .count')).toHaveText('3,000 books')
})

test('books can be filtered by subject, language and format', async ({ page }) => {
  await visit(page, 'Library', 'Books')
  await expect(page.locator('.books .count')).toHaveText('3,000 books')
  await page.getByRole('button', { name: 'Filters' }).click()
  await page.getByPlaceholder(/Science fiction/).fill('Hist')
  await page.getByRole('button', { name: /^History/ }).click()
  await expect(page.locator('.books .count')).toHaveText('750 books')
  await page.getByRole('button', { name: /^Spanish/ }).click()
  await expect(page.locator('.books .count')).toHaveText(/^\d+ books?$/)
  const withLanguage = Number((await page.locator('.books .count').textContent())!.split(' ')[0])
  expect(withLanguage).toBeLessThan(750)
  // Esc closes only the panel; chips remove the filters one by one.
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog', { name: 'Filters' })).toHaveCount(0)
  await page.locator('.chip', { hasText: 'Spanish' }).click()
  await expect(page.locator('.books .count')).toHaveText('750 books')
})

test('subjects screen opens the books of a subject', async ({ page }) => {
  await visit(page, 'Library', 'Subjects')
  await page.getByRole('button', { name: /^Poetry/ }).click()
  await expect(page.getByRole('heading', { name: 'Poetry', level: 1 })).toBeVisible()
  await expect(page.locator('.books .count')).toHaveText('500 books')
})

test('the compact sidebar centres its icons and has no folders button', async ({ page }) => {
  await expect(page.getByRole('button', { name: /Library folders/ })).toHaveCount(0)
  await page.getByRole('button', { name: 'Hide sidebar' }).click()
  const sidebar = page.locator('.sidebar')
  await expect.poll(() => sidebar.evaluate((el) => el.getBoundingClientRect().width)).toBe(68)
  const centre = await sidebar.evaluate((el) => el.getBoundingClientRect().width / 2)
  for (const name of ['Home', 'Library', 'Downloads', 'Settings', 'Show sidebar']) {
    const box = (await page.getByRole('button', { name, exact: true }).locator('svg').boundingBox())!
    expect(Math.abs(box.x + box.width / 2 - centre)).toBeLessThanOrEqual(1.5)
  }
})

test('books can be taken out of a collection, after confirming', async ({ page }) => {
  // Put three books in "To read" from the book panel.
  await visit(page, 'Library', 'Books')
  for (const n of [0, 1, 2]) {
    await page.locator('.cell .card').nth(n).click()
    await page.getByRole('complementary', { name: 'Book details' }).getByRole('button', { name: 'To read' }).click()
  }
  await visit(page, 'My reading', 'To read')
  await expect(page.locator('.books .count')).toHaveText('3 books')

  // Collection cards stay clean: no edit buttons on hover.
  await visit(page, 'Library', 'Collections')
  await expect(page.getByRole('button', { name: /^(Rename|Delete) / })).toHaveCount(0)
  await page.locator('.tile', { hasText: 'To read' }).click()

  await page.getByRole('button', { name: 'Select books' }).click()
  await page.locator('.cell .card').nth(0).click()
  await page.locator('.cell .card').nth(1).click()
  await expect(page.getByRole('toolbar', { name: 'Selection' })).toContainText('2 books selected')

  await page.getByRole('button', { name: 'Remove from collection' }).click()
  await expect(page.getByRole('alertdialog')).toContainText('Remove 2 books from “To read”?')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel' }).click()
  // While picking, the bar says how many there are in all.
  await expect(page.getByRole('toolbar', { name: 'Selection' })).toContainText('of 3')

  await page.getByRole('button', { name: 'Remove from collection' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove from collection' }).click()
  await expect(page.locator('.books .count')).toHaveText('1 book')
  await expect(page.getByRole('toolbar', { name: 'Selection' })).toHaveCount(0)
  await visit(page, 'Library', 'Books')
  await expect(page.locator('.books .count')).toHaveText('3,000 books')
})

test('select all picks every book, Esc leaves selection', async ({ page }) => {
  await visit(page, 'Library', 'Books')
  for (const n of [0, 1]) {
    await page.locator('.cell .card').nth(n).click()
    await page.getByRole('complementary', { name: 'Book details' }).getByRole('button', { name: 'To read' }).click()
  }
  await visit(page, 'My reading', 'To read')
  await page.getByRole('button', { name: 'Select books' }).click()
  await page.getByRole('button', { name: 'Select all' }).click()
  await expect(page.getByRole('toolbar', { name: 'Selection' })).toContainText('2 books selected')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('toolbar', { name: 'Selection' })).toHaveCount(0)
  await expect(page.getByRole('heading', { name: 'To read', level: 1 })).toBeVisible()
})

test('unfavouriting and leaving a collection from the book panel ask first', async ({ page }) => {
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().click()
  const detail = page.getByRole('complementary', { name: 'Book details' })
  const dialog = page.getByRole('alertdialog')

  // Adding needs no confirmation; taking away does.
  const heart = detail.locator('button.heart')
  if ((await heart.getAttribute('aria-pressed')) !== 'true') await heart.click()
  await expect(heart).toHaveAttribute('aria-pressed', 'true')
  await heart.click()
  await expect(dialog).toContainText('Remove from favourites?')
  await dialog.getByRole('button', { name: 'Cancel' }).click()
  await expect(heart).toHaveAttribute('aria-pressed', 'true')
  await heart.click()
  await dialog.getByRole('button', { name: 'Remove' }).click()
  await expect(heart).toHaveAttribute('aria-pressed', 'false')

  const toRead = detail.getByRole('button', { name: 'To read' })
  await toRead.click()
  await expect(toRead).toHaveAttribute('aria-pressed', 'true')
  await toRead.click()
  await expect(dialog).toContainText('Remove from “To read”?')
  await dialog.getByRole('button', { name: 'Cancel' }).click()
  await expect(toRead).toHaveAttribute('aria-pressed', 'true')
  await toRead.click()
  await dialog.getByRole('button', { name: 'Remove from collection' }).click()
  await expect(toRead).toHaveAttribute('aria-pressed', 'false')
})

test('the book panel shows only its collections, and a picker for the rest', async ({ page }) => {
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().click()
  const panel = page.getByRole('complementary', { name: 'Book details' })
  const add = () => panel.getByRole('button', { name: /^(Add to collection|Collections)$/ })
  // Typing a new name and Enter makes it and puts the book in.
  await add().click()
  await panel.getByPlaceholder('Find or name a collection').fill('Summer')
  await page.keyboard.press('Enter')
  await page.keyboard.press('Escape')
  await expect(panel.locator('.chip.on', { hasText: 'Summer' })).toBeVisible()
  // In the picker it has its tick; taking it out from the chip asks first.
  await add().click()
  await expect(panel.getByRole('button', { name: /Summer/, pressed: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await panel.getByRole('button', { name: 'Remove from “Summer”?' }).click()
  await expect(page.getByRole('alertdialog')).toContainText('Remove from “Summer”?')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove from collection' }).click()
  await expect(panel.locator('.chip.on', { hasText: 'Summer' })).toHaveCount(0)
})
