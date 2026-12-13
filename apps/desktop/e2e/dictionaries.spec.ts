import { expect, test, type Page } from '@playwright/test'
import { openPanel } from './settings'

const calls = (page: Page, cmd: string) =>
  page.evaluate((c) => (window as unknown as { __calls: { cmd: string }[] }).__calls.filter((x) => x.cmd === c).length, cmd)

test('dictionaries are downloaded only once it is turned on', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Dictionaries')
  const panel = page.locator('#dictionaries')
  await expect(panel).toContainText('freedict.org')
  expect(await calls(page, 'dictionary_offers')).toBe(0)
  await panel.getByRole('button', { name: 'Turn on downloads' }).click()

  // It starts with the ones explained in the language of the app.
  await expect(panel.getByLabel('Explained in')).toHaveValue('eng')
  await expect(panel.locator('li')).toHaveCount(4)
  await panel.getByLabel('Words in').selectOption('deu')
  await expect(panel.locator('li')).toHaveCount(1)
  await expect(panel.locator('li')).toContainText('517,534 words')
  await expect(panel.locator('li')).toContainText('GNU GPL')

  // A cancelled download leaves nothing, and can be started again.
  const get = panel.getByRole('button', { name: 'Download German → English' })
  await get.click()
  await panel.getByRole('button', { name: 'Cancel' }).click()
  await expect(get).toBeEnabled()
  await get.click()
  await expect(panel.getByText('Installed', { exact: true })).toBeVisible()
  await expect(panel.locator('.folder', { hasText: 'FreeDict deu-eng' })).toBeVisible()

  // Privacy says so, and turning it off there hides the list.
  await openPanel(page, 'Privacy & online')
  await expect(page.locator('#privacy .summary')).toContainText('FreeDict')
  await page.getByText('Download dictionaries from FreeDict').click()
  await expect(page.locator('#privacy .summary')).toHaveText('Nothing leaves this computer')
  await openPanel(page, 'Dictionaries')
  await expect(panel.getByRole('button', { name: 'Turn on downloads' })).toBeVisible()
})

test('a newer edition replaces the old one after asking', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Dictionaries')
  const panel = page.locator('#dictionaries')
  await panel.getByRole('button', { name: 'Turn on downloads' }).click()
  await panel.getByLabel('Explained in').selectOption('spa')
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
