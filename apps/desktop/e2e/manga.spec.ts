import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'

type Call = { cmd: string; args: Record<string, unknown> }
const cmds = (page: Page) => page.evaluate(() => (window as unknown as { __calls: Call[] }).__calls.map((c) => c.cmd))

test('manga: one switch, then a list, sources and a search across them', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await visit(page, 'Discover', 'Manga')
  await expect(page.getByRole('heading', { name: 'Manga, manhwa and comics' })).toBeVisible()
  // Nothing goes online before it is turned on.
  expect((await cmds(page)).filter((c) => c === 'add_download' || c === 'manga_query')).toEqual([])

  // Turning it on fetches the engine by itself; then the sources wait.
  await page.getByRole('button', { name: 'Turn on manga' }).click()
  const lists = page.getByRole('region', { name: 'Extension lists' })
  await expect(lists.getByRole('heading', { name: 'First, a list of extensions' })).toBeVisible({ timeout: 10_000 })

  await lists.getByLabel('Address of the list').fill('https://example.org/index.json')
  await lists.getByRole('button', { name: 'Add list' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Add list' }).click()
  await expect(lists).toContainText('Community list')

  // The user's language first; adult sources stay hidden.
  await expect(page.getByText('Inkwell Comics')).toBeVisible()
  await expect(page.getByText('Tinta Manga')).toHaveCount(0)
  await expect(page.getByText('Night Pages')).toHaveCount(0)
  await page.getByRole('button', { name: 'Add “Inkwell Comics”' }).click()
  await expect(page.getByRole('button', { name: 'Remove “Inkwell Comics”' })).toBeVisible()

  // Search: every added source, together.
  await page.getByRole('tab', { name: /Search/ }).click()
  await expect(page.getByRole('region', { name: 'Inkwell Comics (en)' })).toContainText('Moonlit Blade')
  await page.getByLabel('Search in your sources').fill('tide')
  await page.getByLabel('Search in your sources').press('Enter')
  const shelf = page.getByRole('region', { name: 'Inkwell Comics (en)' })
  await expect(shelf).toContainText('The Quiet Tide')
  await expect(shelf).not.toContainText('Moonlit Blade')

  // A series: its chapters, kept into the manga folder (asked the first time).
  await shelf.getByRole('button', { name: /The Quiet Tide/ }).click()
  await expect(page.getByRole('heading', { name: 'The Quiet Tide' })).toBeVisible()
  const chapters = page.getByRole('region', { name: 'Chapters' })
  await expect(chapters).toContainText('12 chapters')
  await chapters.getByRole('button', { name: 'Download “Chapter 1”' }).click()
  await page.getByRole('button', { name: 'Use this folder' }).click()
  await expect(chapters.getByRole('listitem').filter({ hasText: 'Chapter 1' }).first().getByRole('button', { name: 'Read' })).toBeVisible({ timeout: 10_000 })
  await chapters.getByLabel('Pick “Chapter 2”').click()
  await chapters.getByLabel('Pick “Chapter 4”').click({ modifiers: ['Shift'] })
  await chapters.getByRole('button', { name: 'Download 3 chapters' }).click()
  await expect(chapters).toContainText('4 in your library', { timeout: 15_000 })
  await expect(chapters.getByRole('button', { name: 'Download the 8 missing' })).toBeVisible()
  await page.getByRole('button', { name: 'Back' }).click()

  // Taking a source out asks first.
  await page.getByRole('tab', { name: /Sources/ }).click()
  await page.getByRole('button', { name: 'Remove “Inkwell Comics”' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove' }).click()
  await expect(page.getByRole('button', { name: 'Add “Inkwell Comics”' })).toBeVisible()
})

test('a source on its own: popular, latest, its search and its filters', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await visit(page, 'Discover', 'Manga')
  await page.getByRole('button', { name: 'Turn on manga' }).click()
  const lists = page.getByRole('region', { name: 'Extension lists' })
  await lists.getByLabel('Address of the list').fill('https://example.org/index.json', { timeout: 15_000 })
  await lists.getByRole('button', { name: 'Add list' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Add list' }).click()
  await page.getByRole('button', { name: 'Add “Inkwell Comics”' }).click()
  await page.getByRole('region', { name: 'Your sources' }).getByRole('button', { name: /Inkwell Comics/ }).click()

  await expect(page.getByRole('heading', { name: 'Inkwell Comics' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Moonlit Blade', exact: true })).toBeVisible()
  // More pages come while scrolling.
  await page.getByRole('button', { name: 'Moonlit Blade 2' }).scrollIntoViewIfNeeded()
  await expect(page.getByRole('button', { name: 'Moonlit Blade 2' })).toBeVisible()
  await page.getByRole('radio', { name: 'Latest' }).click()
  await expect(page.getByRole('radio', { name: 'Latest' })).toBeChecked()

  // Its own filters: a genre asked for, one left out.
  await page.getByRole('button', { name: 'Filters' }).click()
  const panel = page.getByRole('complementary', { name: 'Filters' })
  await panel.getByRole('combobox', { name: 'Type' }).click()
  await page.getByRole('option', { name: 'Webtoon' }).click()
  await expect(panel.getByRole('combobox', { name: 'Type' })).toContainText('Webtoon')
  await panel.getByRole('button', { name: 'Fantasy' }).click()
  await panel.getByRole('button', { name: 'Romance' }).click()
  await panel.getByRole('button', { name: 'Romance: only these' }).click()
  await panel.getByRole('button', { name: 'Apply' }).click()
  await expect(page.getByRole('button', { name: /Filters/ })).toContainText('3')
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { __mangaFilters: unknown }).__mangaFilters))
    .toEqual([
      { position: 0, selectState: 3 },
      { position: 3, groupChange: { position: 3, triState: 'INCLUDE' } },
      { position: 3, groupChange: { position: 4, triState: 'EXCLUDE' } },
    ])
  await page.getByRole('button', { name: 'Back' }).click()
  await expect(page.getByRole('region', { name: 'Your sources' })).toBeVisible()
})

