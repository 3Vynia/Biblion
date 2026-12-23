import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'
import { openPanel } from './settings'

const calls = (page: Page, cmd: string) =>
  page.evaluate(
    (c) => (window as unknown as { __calls: { cmd: string; args: Record<string, unknown> }[] }).__calls.filter((x) => x.cmd === c),
    cmd,
  )

async function openFirstBook(page: Page) {
  await page.goto('/dev/mock.html')
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().click()
  return page.getByRole('complementary', { name: 'Book details' })
}

test('looking a book up is off until you allow it', async ({ page }) => {
  const panel = await openFirstBook(page)
  await panel.getByRole('button', { name: 'Find details online' }).click()
  const ask = page.getByRole('alertdialog')
  await expect(ask).toContainText('Look this book up online?')
  await expect(ask).toContainText('openlibrary.org')
  await ask.getByRole('button', { name: 'Cancel' }).click()
  await expect(page.getByRole('dialog', { name: 'Find details online' })).toHaveCount(0)
  expect(await calls(page, 'md_search')).toHaveLength(0)

  await panel.getByRole('button', { name: 'Find details online' }).click()
  await ask.getByRole('button', { name: 'Turn on and search' }).click()
  await expect(page.getByRole('dialog', { name: 'Find details online' })).toBeVisible()
  expect((await calls(page, 'set_online_metadata')).at(-1)?.args.on).toBe(true)

  // Settings shows it as on, and says so in the summary.
  await page.keyboard.press('Escape')
  await openPanel(page, 'Online services')
  await expect(page.getByRole('switch', { name: /Find book details online/ })).toBeChecked()
  await expect(page.locator('#privacy .summary')).toContainText('Open Library')
})

test('pick a match, choose what to take, and confirm', async ({ page }) => {
  const panel = await openFirstBook(page)
  const title = (await panel.locator('h2').textContent())!.trim()
  await panel.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()

  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  await expect(lookup.getByLabel('Title')).toHaveValue(title)
  // Every source in one list: five books and two from AniList.
  await expect(lookup.locator('.result')).toHaveCount(7)
  await expect(lookup.locator('.result').first()).toContainText('Open Library')
  await expect(lookup.locator('.result img').first()).toBeVisible()
  await lookup.locator('.result').first().click()

  // What the book lacks is pre-ticked; replacing what it has is not.
  const field = (name: string) => lookup.locator('.field', { hasText: name })
  await expect(field('Subjects')).toContainText('+ Dragons')
  await expect(field('First published').getByRole('checkbox')).not.toBeChecked()
  await expect(field('Description').getByRole('checkbox')).not.toBeChecked()
  await expect(lookup.getByRole('checkbox', { name: 'Use this cover' })).toBeChecked()

  await field('Description').click()
  await field('Subjects').click()
  await expect(lookup.locator('.selected')).toHaveText(/\d+ changes selected/)

  // Cancelling the confirmation changes nothing.
  await lookup.getByRole('button', { name: 'Update book…' }).click()
  const ask = page.getByRole('alertdialog')
  await expect(ask).toContainText('cover')
  await ask.getByRole('button', { name: 'Cancel' }).click()
  expect(await calls(page, 'update_metadata')).toHaveLength(0)

  await lookup.getByRole('button', { name: 'Update book…' }).click()
  await ask.getByRole('button', { name: 'Update book' }).click()
  await expect(lookup).toHaveCount(0)
  await expect(panel.getByRole('status')).toContainText('from Open Library')
  const saved = (await calls(page, 'update_metadata'))[0].args.metadata as { description: string; tags: string[] }
  expect(saved.description).toContain('there and back again')
  expect(saved.tags).toContain('Dwarves')
  expect((await calls(page, 'md_apply_cover'))[0].args.token).toBe('ol:9000')
  await expect(panel).toContainText('A long journey there and back again')
})

test('no matches and lost connections are explained', async ({ page }) => {
  const panel = await openFirstBook(page)
  await panel.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  await lookup.getByLabel('Title').fill('zzz')
  await lookup.getByLabel('Title').press('Enter')
  await expect(lookup).toContainText('Nothing found')
  await lookup.getByLabel('Title').fill('offline')
  await lookup.getByRole('button', { name: 'Search' }).click()
  await expect(lookup).toContainText('Could not reach Open Library')
  await expect(lookup.getByRole('button', { name: 'Try again' })).toBeVisible()

  // Keys stay in the window: Esc closes it, not the book panel.
  await page.keyboard.press('Escape')
  await expect(lookup).toHaveCount(0)
  await expect(panel).toBeVisible()
})

test('manga and manhwa come from AniList, and one source failing does not hide the other', async ({ page }) => {
  const panel = await openFirstBook(page)
  await panel.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  await lookup.getByLabel('Title', { exact: true }).fill('Solo manga')
  await lookup.getByLabel('Title', { exact: true }).press('Enter')

  await expect(lookup.locator('.source-error')).toContainText('Could not reach Open Library')
  await expect(lookup.getByRole('button', { name: /Open Library/ })).toBeDisabled()
  await expect(lookup.locator('.result')).toHaveCount(2)
  const manhwa = lookup.locator('.result', { hasText: 'Manhwa' })
  await expect(manhwa).toContainText('AniList')
  await expect(manhwa).toContainText('14 volumes')
  await manhwa.click()

  // The description comes with the search; the kind is offered as a subject.
  const field = (name: string) => lookup.locator('.field', { hasText: name })
  await expect(field('Description')).toContainText('Hunters fight monsters')
  await expect(field('Subjects')).toContainText('+ Manhwa')
  await expect(lookup.getByRole('button', { name: /View on AniList/ })).toBeVisible()
  await field('Subjects').click()
  await lookup.getByRole('button', { name: 'Update book…' }).click()
  await expect(page.getByRole('alertdialog')).toContainText('from AniList')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Update book' }).click()
  await expect(panel.getByRole('status')).toContainText('from AniList')
  const tags = ((await calls(page, 'update_metadata'))[0].args.metadata as { tags: string[] }).tags
  expect(tags).toContain('Manhwa')
})

test('results can be narrowed to one source', async ({ page }) => {
  const panel = await openFirstBook(page)
  await panel.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  await expect(lookup.locator('.result')).toHaveCount(7)
  await lookup.locator('.sources').getByRole('button', { name: /AniList/ }).click()
  await expect(lookup.locator('.result')).toHaveCount(2)
  await lookup.locator('.sources').getByRole('button', { name: /^All/ }).click()
  await expect(lookup.locator('.result')).toHaveCount(7)
})

test('a volume of a manga is found by the name of the work', async ({ page }) => {
  const panel = await openFirstBook(page)
  await panel.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  await expect(lookup.locator('.result')).toHaveCount(7)
  await lookup.getByLabel('Title').fill('Blame! Master Edition Tomo 1')
  await lookup.getByRole('button', { name: 'Search', exact: true }).click()
  await expect(lookup.getByLabel('Title')).toHaveValue('Blame!')
  await expect(lookup.locator('.result')).toHaveCount(7)
  expect((await calls(page, 'md_search')).slice(1).map((c) => c.args.title)).toEqual(['Blame! Master Edition Tomo 1', 'Blame! Master Edition', 'Blame!'])
})

test('a whole series is filled in, and its files become CBZ', async ({ page }) => {
  await page.goto('/dev/mock.html?manga')
  await page.getByRole('searchbox').or(page.locator('input[type=search]')).first().fill('Blame!')
  await expect(page.locator('.cell .card')).toHaveCount(3)
  await page.locator('.cell .card', { hasText: 'Tomo 1' }).click()
  const panel = page.getByRole('complementary', { name: 'Book details' })
  await panel.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  await expect(lookup.getByLabel('Title')).toHaveValue('Blame!')
  await lookup.locator('.result', { hasText: 'AniList' }).first().click()
  await lookup.getByText('Also the other 2 books of “Blame! Master Edition”').click()
  await lookup.getByText('Write them inside the files too').click()
  await lookup.getByRole('button', { name: 'Update book…' }).click()
  const ask = page.getByRole('alertdialog')
  await expect(ask).toContainText('The other 2 books')
  expect(await calls(page, 'update_metadata')).toHaveLength(0)
  await ask.getByRole('button', { name: 'Update book' }).click()

  // Files are asked about apart, saying what will be made and its size.
  await expect(ask).toContainText('3 comics are in a format that cannot be written')
  await expect(ask).toContainText('MB')
  const saved = (await calls(page, 'update_metadata')).map((c) => c.args.metadata as { title: string; authors: string[]; description: string | null })
  expect(saved.map((m) => m.title)).toEqual([1, 2, 3].map((n) => `Blame! Master Edition Tomo ${n}`))
  expect(saved.every((m) => m.authors.length > 0)).toBe(true)
  expect(await calls(page, 'embed_details')).toHaveLength(0)
  await expect(ask.getByRole('checkbox', { name: /Delete the originals/ })).toBeChecked()
  await ask.getByRole('button', { name: 'Convert' }).click()
  await expect(page.locator('.status')).toContainText(/Writing details: \d of 3/)
  await expect(page.locator('.status')).toContainText('3 comics converted to CBZ, and their originals deleted.')
  expect((await calls(page, 'embed_details'))[0].args.replace).toBe(true)
  await expect(page.locator('.cell .badge')).toHaveText(['CBZ', 'CBZ', 'CBZ'])

  // A CBZ is written as it is, and only after confirming.
  await panel.getByRole('button', { name: 'Write the details into the file' }).click()
  await ask.getByRole('button', { name: 'Cancel' }).click()
  expect(await calls(page, 'embed_details')).toHaveLength(1)
})

test('what is ticked goes to the whole series, over what each volume had', async ({ page }) => {
  await page.goto('/dev/mock.html?manga&misnamed')
  await page.locator('input[type=search]').first().fill('Blame!')
  await page.locator('.cell .card', { hasText: 'Tomo 1' }).click()
  await page.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  await lookup.locator('.result', { hasText: 'AniList' }).first().click()
  const tick = (name: string) => lookup.getByRole('checkbox', { name: new RegExp(`^${name} `) })
  // The volume has an author already, so it is not ticked until asked.
  await expect(tick('Author')).not.toBeChecked()
  await lookup.locator('.field', { hasText: 'Author' }).click()
  await lookup.locator('.field', { hasText: 'Subjects' }).click()
  await expect(tick('Author')).toBeChecked()
  await expect(tick('Subjects')).toBeChecked()
  await lookup.getByText('Also the other 2 books of “Blame! Master Edition”').click()
  await lookup.getByRole('button', { name: 'Update book…' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Update book' }).click()
  await expect(lookup).toBeHidden()
  const saved = (await calls(page, 'update_metadata')).map((c) => c.args.metadata as { title: string; authors: string[]; tags: string[] })
  expect(saved.map((m) => m.title)).toEqual([1, 2, 3].map((n) => `Blame! Master Edition Tomo ${n}`))
  expect(saved.every((m) => m.authors.join() !== 'Blame Master')).toBe(true)
  expect(new Set(saved.map((m) => m.authors.join()))).toHaveProperty('size', 1)
  expect(saved.every((m) => m.tags.includes('Manga') && m.tags.length > 1)).toBe(true)
})

test('the original comic stays when asked to', async ({ page }) => {
  await page.goto('/dev/mock.html?manga')
  await page.locator('input[type=search]').first().fill('Blame!')
  await page.locator('.cell .card', { hasText: 'Tomo 2' }).click()
  await page.getByRole('button', { name: 'Write the details into the file' }).click()
  const ask = page.getByRole('alertdialog')
  await ask.getByText('Delete the original when it is done').click()
  await ask.getByRole('button', { name: 'Convert' }).click()
  await expect(page.locator('.status')).toContainText('1 CBZ copy made.')
  expect((await calls(page, 'embed_details'))[0].args.replace).toBe(false)
})

test('a book with nothing left to update can still be written into its file', async ({ page }) => {
  await page.goto('/dev/mock.html?manga')
  await page.locator('input[type=search]').first().fill('Blame!')
  await page.locator('.cell .card', { hasText: 'Tomo 2' }).click()
  await page.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  await lookup.locator('.result').first().click()
  await expect(lookup.locator('footer')).toContainText('selected')
  // Wait for the second answer, which ticks more; then untick it all.
  await expect(lookup.locator('.compare')).toContainText('Description')
  const ticked = lookup.locator('.compare input[type=checkbox]:checked')
  while (await ticked.count()) await ticked.first().uncheck({ force: true })
  await expect(lookup.locator('footer .primary')).toBeDisabled()
  await lookup.getByText('Write them inside the files too').click()
  await lookup.getByRole('button', { name: 'Write into the file…' }).click()
  await expect(lookup).toBeHidden()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Convert' }).click()
  await expect(page.locator('.status')).toContainText('1 comic converted to CBZ')
  expect(await calls(page, 'update_metadata')).toHaveLength(0)
})

test('comics can also be looked up in the Grand Comics Database, issue by issue', async ({ page }) => {
  await page.goto('/dev/mock.html?manga')
  await page.locator('input[type=search]').first().fill('Blame!')
  await page.locator('.cell .card', { hasText: 'Tomo 1' }).click()
  await page.getByRole('button', { name: 'Find details online' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  // Off until it is turned on here.
  await expect(lookup.locator('.offer')).toContainText('Grand Comics Database')
  await expect(lookup.locator('.result').first()).toBeVisible()
  await expect(lookup.locator('.result .src.gcd')).toHaveCount(0)
  await lookup.locator('.offer').getByRole('button', { name: 'Turn on and search' }).click()
  await expect(lookup.locator('.offer')).toHaveCount(0)
  const series = lookup.locator('.result', { has: page.locator('.src.gcd') })
  await expect(series).toContainText('Avatar Press')
  await expect(series).toContainText('100 issues')
  await series.click()
  // This issue's own people and date; the name of the series is not a title.
  await expect(lookup.locator('.compare')).toContainText('Writer 1, Rafa Lopez')
  await expect(lookup.locator('.compare')).toContainText('January 2015')
  await expect(lookup.locator('.compare .field-label', { hasText: /^Title$/ })).toHaveCount(0)
  expect((await calls(page, 'md_details')).at(-1)?.args).toEqual({ source: 'gcd', key: '64241', number: '1' })

  // The series: the second is filled in, and the limit stops it at the third.
  await lookup.getByText(/Also the other 2 books/).click()
  await lookup.getByRole('button', { name: 'Update book…' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Update book' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Updated 2 books' })).toContainText('answers only 30 searches an hour')
  const saved = await calls(page, 'update_metadata')
  expect(saved.map((c) => (c.args.metadata as { authors: string[] }).authors[0])).toEqual(['Writer 1', 'Writer 2'])
})

test('authors missing in the source come from the issues next to it', async ({ page }) => {
  await page.goto('/dev/mock.html?manga&gap')
  await page.locator('input[type=search]').first().fill('Blame!')
  const open = async (tome: string) => {
    await page.locator('.cell .card', { hasText: tome }).click()
    await page.getByRole('button', { name: 'Find details online' }).click()
  }
  const lookup = page.getByRole('dialog', { name: 'Find details online' })
  const series = lookup.locator('.result', { has: page.locator('.src.gcd') })
  await open('Tomo 2')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn on and search' }).click()
  await expect(lookup.locator('.result').first()).toBeVisible()
  await lookup.locator('.offer').getByRole('button', { name: 'Turn on and search' }).click()
  // Nothing is known of the others yet, and it says so.
  await series.click()
  await expect(lookup.locator('.compare')).toContainText('does not have the authors of this issue yet')
  // Back to the results, then closed: the search behind stays.
  await page.keyboard.press('Escape')
  await expect(lookup.locator('.compare')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(lookup).toHaveCount(0)
  await expect(page.locator('input[type=search]').first()).toHaveValue('Blame!')

  // Filling the series from the first: the second gets what both sides agree on.
  await open('Tomo 1')
  await series.click()
  await expect(lookup.locator('.compare')).toContainText('Matt Kindt, Rafa Lopez')
  await lookup.getByText(/Also the other 2 books/).click()
  await lookup.getByRole('button', { name: 'Update book…' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Update book' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Updated 3 books' })).toBeVisible()
  const last = (await calls(page, 'update_metadata')).at(-1)!.args.metadata as { series_index: number; authors: string[] }
  expect([last.series_index, last.authors]).toEqual([2, ['Matt Kindt', 'Rafa Lopez']])
})
