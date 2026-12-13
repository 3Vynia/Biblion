import { expect, test, type Page } from '@playwright/test'

async function open(page: Page, title: string) {
  await page.goto('/dev/mock.html?more')
  await page.locator('#search').fill(title)
  await page.locator('.cell .card').first().dblclick()
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible()
}

/** Waits for a chapter of the book to hold this text. */
const expectText = (page: Page, selector: string, text: string) =>
  expect
    .poll(async () => {
      for (const f of page.frames())
        if (f.url().startsWith('blob:') && (await f.locator(selector, { hasText: text }).count().catch(() => 0))) return true
      return false
    })
    .toBe(true)

test('a FictionBook opens in the reader with its contents', async ({ page }) => {
  await open(page, 'Sample in FB2')
  await expectText(page, 'p', 'The keeper lit the lamp')
  await page.getByRole('button', { name: 'Contents' }).click()
  await expect(page.getByText('The second light')).toBeVisible()
})

test('a text document opens as a book, with chapters and notes', async ({ page }) => {
  await open(page, 'Sample in DOCX')
  await expectText(page, 'i', 'folded twice')
  await page.getByRole('button', { name: 'Contents' }).click()
  await page.getByRole('button', { name: 'The answer' }).click()
  await expectText(page, 'p', 'She burned it.')
})

test('a scanned book opens in the page reader, always left to right', async ({ page }) => {
  await open(page, 'Sample in DJVU')
  await expect(page.locator('.reader img').first()).toBeVisible()
})

test('the format filter offers only what the library has', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: /^Books/ }).click()
  await page.getByRole('button', { name: /^Filters/ }).click()
  await expect(page.getByRole('button', { name: 'EPUB', exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'DjVu', exact: true })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Audiobook', exact: true })).toHaveCount(0)
})

test('the Formats screen also names the formats without books', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: /Formats/ }).click()
  const others = page.locator('section', { hasText: 'Biblion also reads' })
  await expect(others.getByText('DjVu', { exact: true })).toBeVisible()
  await expect(others.getByText('EPUB', { exact: true })).toHaveCount(0)
})
