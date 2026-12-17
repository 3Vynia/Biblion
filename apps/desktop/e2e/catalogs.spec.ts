import { expect, test } from '@playwright/test'

type Call = { cmd: string; args: Record<string, unknown> }
const calls = (page: import('@playwright/test').Page) => page.evaluate(() => (window as unknown as { __calls: Call[] }).__calls.map((c) => ({ cmd: c.cmd, args: c.args })))

test('a catalog is added, browsed, searched and its books downloaded; nothing goes online before', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: 'Catalogs', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Book catalogs (OPDS)' })).toBeVisible()
  expect((await calls(page)).some((c) => c.cmd === 'catalog_feed')).toBe(false)

  await page.getByRole('button', { name: 'Turn on catalogs' }).click()
  const form = page.getByRole('form', { name: 'Add a catalog' })
  await form.getByLabel('Address').fill('https://elsewhere.example/opds')
  await form.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(form.getByRole('alert')).toContainText('Could not reach')

  await form.getByLabel('Address').fill('https://books.example/opds')
  await form.getByLabel(/^User/).fill('ana')
  await form.getByLabel('Password').fill('secret')
  await form.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(form).toHaveCount(0)
  const rail = page.getByRole('navigation', { name: 'Catalogs' })
  await expect(rail).toContainText('Home library')
  await expect(rail).toContainText('books.example · ana')

  // Shelves lead to books, and the trail leads back.
  await page.getByRole('button', { name: /Recently added/ }).click()
  await expect(page.locator('.book')).toHaveCount(3)
  await expect(page.locator('.book').first()).toContainText('Mara Quill')
  await page.getByRole('button', { name: 'Add “The Lighthouse” as EPUB' }).click()
  await expect
    .poll(async () => (await calls(page)).find((c) => c.cmd === 'add_download')?.args)
    .toMatchObject({ kind: 'catalog', title: 'The Lighthouse' })
  const id = JSON.parse((await calls(page)).find((c) => c.cmd === 'add_download')!.args.id as string)
  expect(id).toEqual({ catalog: '1', url: 'https://books.example/opds/get/1.epub', format: 'epub', title: 'The Lighthouse', author: 'Mara Quill' })
  await expect(page.locator('.book').first().getByRole('progressbar')).toBeVisible()

  await page.getByRole('searchbox', { name: 'Search this catalog' }).fill('salt')
  await page.keyboard.press('Enter')
  await expect(page.locator('.book')).toHaveCount(1)
  await expect(page.locator('.book')).toContainText('Salt Roads')
  await page.getByRole('list', { name: 'Where you are' }).getByRole('button', { name: 'Home library' }).click()
  await expect(page.getByRole('button', { name: /Recently added/ })).toBeVisible()

  // Removing it asks first.
  await rail.getByRole('button', { name: 'Remove “Home library”' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel' }).click()
  await expect(rail).toContainText('Home library')
  await rail.getByRole('button', { name: 'Remove “Home library”' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove' }).click()
  await expect(rail).toContainText('No catalogs yet.')
})

test('catalogs have their own switch under Privacy, off at first', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: 'Privacy & online', exact: true }).click()
  const on = page.getByRole('switch', { name: 'Open book catalogs' })
  await expect(on).not.toBeChecked()
})
