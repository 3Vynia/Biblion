import { expect, test, type Page } from '@playwright/test'
import { openPanel, choose } from './settings'

const calls = (page: Page, cmd: string) =>
  page.evaluate((c) => (window as unknown as { __calls: { cmd: string }[] }).__calls.filter((x) => x.cmd === c).length, cmd)

test('dictionaries are downloaded only once it is turned on', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Dictionaries')
  const panel = page.locator('#dictionaries')
  await expect(panel).toContainText('Wiktionary')
  expect(await calls(page, 'dictionary_offers')).toBe(0)
  await panel.getByRole('button', { name: 'Turn on downloads' }).click()

  // Every language is there, with the reader's own first.
  await expect(panel.getByRole('combobox', { name: 'Explained in' })).toHaveText('Any language')
  await expect(panel.locator('li')).toHaveCount(13)
  await expect(panel.locator('li').first()).toContainText('English')
  await expect(panel.locator('li').first()).toContainText('812,474 words')
  // A language explained in itself; one without a code has its source's name.
  await expect(panel.getByRole('button', { name: 'Download Spanish → Spanish' })).toBeVisible()
  await expect(panel.getByText('Old Galician-Portuguese → English')).toBeVisible()
  await expect(panel.getByText('English → Simple English')).toBeVisible()
  // Both sources in one list, whatever codes they use.
  await choose(panel.getByRole('combobox', { name: 'Words in' }), 'French')
  await expect(panel.locator('li')).toHaveCount(3)
  await choose(panel.getByRole('combobox', { name: 'Words in' }), 'German')
  await expect(panel.locator('li')).toHaveCount(1)
  await expect(panel.locator('li')).toContainText('517,534 words')
  await expect(panel.locator('li')).toContainText('GNU GPL')

  // A cancelled download leaves nothing, and can be started again.
  const get = panel.getByRole('button', { name: 'Download German → English' })
  await get.click()
  await expect(panel.getByRole('progressbar')).not.toHaveAttribute('aria-valuenow', '0')
  await panel.getByRole('button', { name: 'Cancel' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel the download' }).click()
  await expect(get).toBeEnabled()
  await get.click()
  await expect(panel.getByText('Installed', { exact: true })).toBeVisible()
  await expect(panel.locator('.folder', { hasText: 'FreeDict deu-eng' })).toBeVisible()

  // Privacy says so, and turning it off there hides the list.
  await openPanel(page, 'Privacy & online')
  await expect(page.locator('#privacy .summary')).toContainText('dictionaries')
  await page.locator('#privacy').getByText('Download dictionaries', { exact: true }).click()
  await expect(page.locator('#privacy .summary')).toHaveText('Nothing leaves this computer')
  await openPanel(page, 'Dictionaries')
  await expect(panel.getByRole('button', { name: 'Turn on downloads' })).toBeVisible()
})

test('a newer edition replaces the old one after asking', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Dictionaries')
  const panel = page.locator('#dictionaries')
  await panel.getByRole('button', { name: 'Turn on downloads' }).click()
  await choose(panel.getByRole('combobox', { name: 'Explained in' }), 'Spanish')
  await panel.getByRole('button', { name: 'Update' }).click()
  const dialog = page.getByRole('alertdialog')
  await expect(dialog).toContainText('2026.12.07')
  await dialog.getByRole('button', { name: 'Update' }).click()
  await expect(panel.getByText('Installed', { exact: true })).toBeVisible()
  await expect(panel.locator('.folder', { hasText: 'Català-español' })).toHaveCount(0)
})

test('the credits of a dictionary are plain text', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Dictionaries')
  await page.getByRole('button', { name: 'Credits' }).click()
  await expect(page.locator('.credits')).toHaveText('Made by Someone.\nLicence: CC BY-SA', { useInnerText: true })
  await expect(page.locator('.credits b')).toHaveCount(0)
})
