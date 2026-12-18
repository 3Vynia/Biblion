import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'

const offline = (page: Page, on: boolean) => page.evaluate((v) => ((window as unknown as { __offline: boolean }).__offline = v), on)

test('downloads survive a cut, wait in line and can be paused', async ({ page }) => {
  await page.goto('/dev/mock.html')
  // Nothing to see until there is something.
  await expect(page.getByRole('button', { name: /^Downloads/ })).toHaveCount(0)
  await visit(page, 'Discover', 'Free books')
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  await page.getByRole('button', { name: 'Most popular' }).click()
  const about = page.getByRole('complementary', { name: 'About this book' })
  for (const title of ['Frankenstein', 'Dracula']) {
    await page.locator('.book', { hasText: title }).first().click()
    await expect(about).toContainText(title)
    await about.getByRole('button', { name: 'Add to library' }).click()
  }

  // The menu shows how it goes, from any screen.
  await page.locator('.sidebar').getByRole('button', { name: /^Downloads/ }).click()
  const row = (title: string) => page.locator('.downloads li', { hasText: title })
  await expect(row('Frankenstein').getByRole('progressbar')).not.toHaveAttribute('aria-valuenow', '0')

  // The connection goes: it says so, keeps what it has and comes back alone.
  await offline(page, true)
  await expect(row('Frankenstein')).toContainText('It goes on by itself')
  const kept = Number(await row('Frankenstein').getByRole('progressbar').getAttribute('aria-valuenow'))
  expect(kept).toBeGreaterThan(0)
  await row('Dracula').getByRole('button', { name: 'Pause' }).click()
  await expect(row('Dracula')).toContainText('Paused')
  await offline(page, false)
  await expect(page.getByRole('status')).toContainText('“Frankenstein” is in your library')
  await expect(row('Frankenstein').getByRole('button', { name: 'Read' })).toBeVisible()

  // Cancelling asks only when something would be lost.
  await row('Dracula').getByRole('button', { name: 'Go on' }).click()
  await expect(row('Dracula').getByRole('progressbar')).not.toHaveAttribute('aria-valuenow', '0')
  await row('Dracula').getByRole('button', { name: 'Pause' }).click()
  await row('Dracula').getByRole('button', { name: 'Cancel' }).click()
  await expect(page.getByRole('alertdialog')).toContainText('What came of “Dracula” is deleted')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel the download' }).click()
  await expect(row('Dracula')).toHaveCount(0)
  await page.getByRole('button', { name: 'Clear the list' }).click()
  await expect(page.getByText('Nothing is being downloaded')).toBeVisible()
})
