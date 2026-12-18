import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'
import { openPanel } from './settings'

type Call = { cmd: string; args: Record<string, unknown> }
const calls = (page: Page, cmd: string) =>
  page.evaluate((c) => (window as unknown as { __calls: Call[] }).__calls.filter((x) => x.cmd === c).map((x) => x.args), cmd)

test('the first download asks where its service keeps things, and Settings can change it', async ({ page }) => {
  await page.goto('/dev/mock.html?nofolders')
  await visit(page, 'Discover', 'Free books')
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
  await page.evaluate(() => (window.__nextPath = '/home/ana/Biblion/Audiobooks'))
  await librivox.getByRole('button', { name: 'Choose…' }).click()
  const change = page.getByRole('alertdialog')
  await expect(change).toContainText('/home/ana/Biblion/Audiobooks')
  await change.getByRole('button', { name: 'Change folder' }).click()
  await expect.poll(() => calls(page, 'change_download_folder')).toEqual([{ service: 'librivox', path: '/home/ana/Biblion/Audiobooks', bring: false }])
})

test('locations: a service moves into the Biblion folder, with what it downloaded', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Library')
  const card = page.locator('#library .locations')
  await expect(card).toContainText('The Biblion folder')
  await expect(card).toContainText('/home/ana/Biblion')
  const manga = card.locator('.service').filter({ hasText: 'Manga' })
  await expect(manga).toContainText('Not chosen yet')
  // A chosen folder outside the Biblion folder can come back to it.
  await page.evaluate(() => (window.__nextPath = '/comics'))
  await manga.getByRole('button', { name: 'Choose…' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Change folder' }).click()
  await expect(manga).toContainText('/comics')
  await manga.getByRole('button', { name: 'Use the Biblion folder' }).click()
  const ask = page.getByRole('alertdialog')
  await expect(ask).toContainText('/comics')
  await expect(ask).toContainText('/books/Manga')
  await expect(ask.getByLabel(/Move the 3 downloads Biblion made there/)).toBeChecked()
  await ask.getByRole('button', { name: 'Change folder' }).click()
  await expect(card).toContainText('3 downloads moved.')
})
