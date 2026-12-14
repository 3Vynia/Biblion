import { expect, test, type Page } from '@playwright/test'
import { openPanel } from './settings'

const calls = (page: Page, cmd: string) =>
  page.evaluate((c) => (window as unknown as { __calls: { cmd: string }[] }).__calls.filter((x) => x.cmd === c).length, cmd)

const openFree = async (page: Page) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: 'Free books' }).click()
}

test('free books ask nothing until a source is turned on', async ({ page }) => {
  await openFree(page)
  await expect(page.getByText('gutenberg.org')).toBeVisible()
  expect(await calls(page, 'free_search')).toBe(0)
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  // On, but still nothing is asked until the user searches.
  await expect(page.getByPlaceholder('Title or author')).toBeFocused()
  expect(await calls(page, 'free_search')).toBe(0)

  // The other source stays off, and Settings shows both.
  await page.getByRole('radio', { name: 'LibriVox' }).click()
  await expect(page.getByRole('button', { name: 'Turn on LibriVox' })).toBeVisible()
  await openPanel(page, 'Privacy & online')
  await expect(page.getByRole('switch', { name: /from Project Gutenberg/ })).toBeChecked()
  await expect(page.getByRole('switch', { name: /from LibriVox/ })).not.toBeChecked()
  await expect(page.locator('#privacy .summary')).toContainText('Project Gutenberg')
})

test('search, download and read a free book', async ({ page }) => {
  await openFree(page)
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  await page.getByRole('button', { name: 'Most popular' }).click()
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
  await page.getByRole('button', { name: 'Free books' }).click()
  await page.locator('.book').first().click()
  await about.getByRole('button', { name: 'Read', exact: true }).click()
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible()
})

test('an audiobook needs a folder first', async ({ page }) => {
  await openFree(page)
  await page.getByRole('radio', { name: 'LibriVox' }).click()
  await page.getByRole('button', { name: 'Turn on LibriVox' }).click()
  await page.getByPlaceholder('Title or author').fill('galdós')
  await page.keyboard.press('Enter')
  await page.locator('.book').first().click()
  await expect(page.getByRole('button', { name: 'Add to library' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Open Settings' }).click()
  await expect(page.getByRole('button', { name: 'Add audiobook folder…' })).toBeVisible()
})
