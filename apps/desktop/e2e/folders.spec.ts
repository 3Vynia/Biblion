import { expect, test, type Page } from '@playwright/test'
import { openPanel } from './settings'

type Call = { cmd: string; args: Record<string, unknown> }
const calls = (page: Page, cmd: string) =>
  page.evaluate((c) => (window as unknown as { __calls: Call[] }).__calls.filter((x) => x.cmd === c).map((x) => x.args), cmd)

test('the first download asks where its service keeps things, and Settings can change it', async ({ page }) => {
  await page.goto('/dev/mock.html?nofolders')
  await page.getByRole('button', { name: 'Free books' }).click()
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  await page.getByPlaceholder('Title or author').fill('frankenstein')
  await page.keyboard.press('Enter')
  await page.locator('.book').first().click()
  const about = page.getByRole('complementary', { name: 'About this book' })

  // Cancelled: nothing is downloaded.
  await about.getByRole('button', { name: 'Add to library' }).click()
  const ask = page.getByRole('dialog', { name: 'Where should Project Gutenberg go?' })
  await expect(ask).toContainText('/books/Project Gutenberg')
  await expect(ask).toContainText('Author › Title (number).epub')
  await page.keyboard.press('Escape')
  await expect(ask).toHaveCount(0)
  expect(await calls(page, 'add_download')).toHaveLength(0)

  // Taken: the folder is kept, then the download starts.
  await about.getByRole('button', { name: 'Add to library' }).click()
  await ask.getByRole('button', { name: 'Use this folder' }).click()
  await expect(ask).toHaveCount(0)
  expect(await calls(page, 'set_download_folder')).toEqual([{ service: 'gutenberg', path: '/books/Project Gutenberg' }])
  await expect.poll(async () => (await calls(page, 'add_download')).length).toBe(1)

  // Settings shows each service; one not chosen yet offers the suggestion.
  await openPanel(page, 'Library')
  const card = page.locator('#library .service')
  await expect(card.filter({ hasText: 'Project Gutenberg' })).toContainText('/books/Project Gutenberg')
  const librivox = card.filter({ hasText: 'LibriVox' })
  await expect(librivox).toContainText('Not chosen yet. Suggested: /home/ana/Biblion/LibriVox')
  await librivox.getByRole('button', { name: 'Use the suggested one' }).click()
  await expect(librivox).toContainText('Author › Title (number) › chapters')
  // A folder outside the library becomes an audiobook folder.
  await expect(page.locator('#library')).toContainText('/home/ana/Biblion/LibriVox')
})
