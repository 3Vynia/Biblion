import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'
import { choose, openPanel } from './settings'

const calls = (page: Page, cmd: string) =>
  page.evaluate((c) => (window as unknown as { __calls: { cmd: string }[] }).__calls.filter((x) => x.cmd === c).length, cmd)

const openFree = async (page: Page, section = 'Free books') => {
  await page.goto('/dev/mock.html')
  await visit(page, 'Discover', section)
}

test('free books ask nothing until a source is turned on', async ({ page }) => {
  await openFree(page)
  await expect(page.getByText('gutenberg.org')).toBeVisible()
  expect(await calls(page, 'free_search')).toBe(0)
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  // On, it opens with the most popular.
  await expect(page.getByPlaceholder('Title or author')).toBeFocused()
  await expect(page.locator('.book')).toHaveCount(25)
  expect(await calls(page, 'free_search')).toBe(1)

  // The other source stays off, and Settings shows both.
  await visit(page, 'Discover', 'Free audiobooks')
  await expect(page.getByRole('button', { name: 'Turn on LibriVox' })).toBeVisible()
  await openPanel(page, 'Online services')
  await expect(page.getByRole('switch', { name: /from Project Gutenberg/ })).toBeChecked()
  await expect(page.getByRole('switch', { name: /from LibriVox/ })).not.toBeChecked()
  await expect(page.locator('#privacy .summary')).toContainText('Project Gutenberg')
})

test('search, download and read a free book', async ({ page }) => {
  await openFree(page)
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  await expect(page.locator('.book')).toHaveCount(25)
  // Covers come for the books in sight, not for the whole list.
  await expect(page.locator('.book img').first()).toBeVisible()
  expect(await calls(page, 'free_cover')).toBeLessThan(25)
  await page.getByRole('button', { name: 'Show more' }).click()
  await expect(page.locator('.book')).toHaveCount(30)

  await page.getByPlaceholder('Title or author').fill('frankenstein')
  await page.keyboard.press('Enter')
  await expect(page.locator('.book')).toHaveCount(5)
  await page.locator('.book').first().click()
  const about = page.getByRole('complementary', { name: 'About this book' })
  await expect(about).toContainText('Public domain in the USA.')
  await expect(about).toContainText('A story that everyone knows')

  // A cancelled download can be started again.
  await about.getByRole('button', { name: 'Add to library' }).click()
  await expect(about.getByRole('progressbar')).not.toHaveAttribute('aria-valuenow', '0')
  await about.getByRole('button', { name: 'Cancel' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel the download' }).click()
  await about.getByRole('button', { name: 'Add to library' }).click()

  // It goes on while looking elsewhere, and says when it is done.
  await page.getByRole('button', { name: 'Home', exact: true }).click()
  await expect(page.getByRole('status')).toContainText('“Frankenstein” is in your library')
  await visit(page, 'Discover', 'Free books')
  await page.locator('.book').first().click()
  await about.getByRole('button', { name: 'Read', exact: true }).click()
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible()
})

test('an audiobook needs a folder first', async ({ page }) => {
  await openFree(page, 'Free audiobooks')
  await page.getByRole('button', { name: 'Turn on LibriVox' }).click()
  await page.getByPlaceholder('Title or author').fill('galdós')
  await page.keyboard.press('Enter')
  await page.locator('.book').first().click()
  await expect(page.getByRole('button', { name: 'Add to library' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Open Settings' }).click()
  await expect(page.getByRole('button', { name: 'Add audiobook folder…' })).toBeVisible()
})

test('each screen keeps its own search', async ({ page }) => {
  await openFree(page)
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  const field = page.getByPlaceholder('Title or author')
  await field.fill('zzz')
  await page.keyboard.press('Enter')
  await page.getByRole('button', { name: 'Jane Austen' }).click()
  await expect(field).toHaveValue('Jane Austen')
  await visit(page, 'Discover', 'Free audiobooks')
  await page.getByRole('button', { name: 'Turn on LibriVox' }).click()
  await expect(field).toHaveValue('')
  await visit(page, 'Discover', 'Free books')
  await expect(field).toHaveValue('Jane Austen')
})

test('books are filtered by subject, language and order', async ({ page }) => {
  await openFree(page)
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  await expect(page.locator('.book')).toHaveCount(25)
  await page.getByRole('radio', { name: 'Horror' }).click()
  await expect(page.locator('.book')).toHaveCount(9)
  await choose(page.getByRole('combobox', { name: 'Sort' }), 'Newest')
  const last = () => page.evaluate(() => (window as unknown as { __calls: { cmd: string; args: { search: object } }[] }).__calls.filter((c) => c.cmd === 'free_search').at(-1)?.args.search)
  await expect.poll(last).toMatchObject({ topic: 'horror', sort: 'newest', language: '', page: 0 })
  await page.getByRole('radio', { name: 'Everything' }).click()
  await expect(page.locator('.book')).toHaveCount(25)
  // Going back to a list already seen asks for nothing.
  const asked = await calls(page, 'free_search')
  await page.getByRole('radio', { name: 'Horror' }).click()
  await expect(page.locator('.book')).toHaveCount(9)
  expect(await calls(page, 'free_search')).toBe(asked)
})

test.describe('in Spanish', () => {
  test.use({ locale: 'es-CO' })
  test('it begins with books in Spanish', async ({ page }) => {
    await page.goto('/dev/mock.html')
    await page.getByRole('button', { name: 'Descubrir' }).click()
    await page.getByRole('group', { name: 'Descubrir', exact: true }).getByRole('button', { name: /^Libros gratis/ }).click()
    await page.getByRole('button', { name: /Project Gutenberg/ }).click()
    await expect(page.getByRole('combobox', { name: 'Idioma' })).toContainText(/español/i)
  })
})
