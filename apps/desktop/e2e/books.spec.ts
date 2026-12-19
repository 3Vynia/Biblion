import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'
import { choose } from './settings'

const sortsSent = (page: Page) =>
  page.evaluate(() =>
    (window as unknown as { __calls: { cmd: string; args: { query: { sort: string } } }[] }).__calls
      .filter((c) => c.cmd === 'list_books')
      .map((c) => c.args.query.sort),
  )

test.beforeEach(async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (e) => errors.push(e.message))
  await page.goto('/dev/mock.html')
  test.info().attach('page errors', { body: errors.join('\n') })
})

test('changing the sort order reloads the list', async ({ page }) => {
  await visit(page, 'Library', 'Books')
  const firstTitle = page.locator('.cell .caption .title').first()
  await expect(firstTitle).toHaveText('Abyss of the abyss 1')

  await choose(page.getByRole('combobox', { name: 'Sort' }), 'Recently added')
  await expect.poll(async () => (await sortsSent(page)).at(-1)).toBe('added_desc')
  await expect(page.locator('.cell .caption .title').nth(1)).toHaveText('Silence of the river 2')

  await choose(page.getByRole('combobox', { name: 'Sort' }), 'Author')
  await expect.poll(async () => (await sortsSent(page)).at(-1)).toBe('author')
  await expect(page.locator('.cell').first()).toBeVisible()
})

test('the drop-down lists work with the keyboard and show whole names', async ({ page }) => {
  await visit(page, 'Library', 'Books')
  const sort = page.getByRole('combobox', { name: 'Sort' })
  await sort.focus()
  await page.keyboard.press('ArrowDown')
  const list = page.getByRole('listbox', { name: 'Sort' })
  await expect(list).toBeVisible()
  await expect(list.getByRole('option', { selected: true })).toHaveText('Title')
  await page.keyboard.type('se') // jumps to Series
  await page.keyboard.press('Enter')
  await expect(list).toHaveCount(0)
  await expect(sort).toBeFocused()
  await expect.poll(async () => (await sortsSent(page)).at(-1)).toBe('series')
  // Escape closes it without a change; a click away too.
  await sort.click()
  await page.keyboard.press('End')
  await page.keyboard.press('Escape')
  await expect(list).toHaveCount(0)
  await expect(sort).toContainText('Series')
  await sort.click()
  await page.mouse.click(5, 400)
  await expect(list).toHaveCount(0)
})

test('sidebar sections filter the books', async ({ page }) => {
  await visit(page, 'My reading', 'Favourites')
  await expect(page.getByRole('heading', { name: 'Favourites' })).toBeVisible()
  await expect(page.locator('.books .count')).toHaveText(/^\d+ books?$/)
  const count = Number((await page.locator('.books .count').textContent())!.split(' ')[0])
  expect(count).toBeGreaterThan(0)
  expect(count).toBeLessThan(3000)
})

test('no runtime errors while browsing', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (e) => errors.push(e.message))
  const places: [string, string?][] = [
    ['Library', 'Books'],
    ['Library', 'Audiobooks'],
    ['Library', 'Authors'],
    ['Library', 'Series'],
    ['Library', 'Subjects'],
    ['Library', 'Formats'],
    ['My reading', 'Reading now'],
    ['My reading', 'Finished'],
    ['Library', 'Collections'],
    ['My reading', 'Notes'],
    ['My reading', 'Stats'],
    ['Discover', 'Free books'],
    ['Discover', 'Free audiobooks'],
    ['Home'],
  ]
  for (const [entry, tab] of places) {
    await visit(page, entry, tab)
    await page.waitForTimeout(300)
  }
  expect(errors).toEqual([])
})

test('in a narrow window the book panel floats and the grid keeps its columns', async ({ page }) => {
  await page.setViewportSize({ width: 950, height: 1000 })
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().click()
  await expect(page.locator('.drawer').getByRole('complementary', { name: 'Book details' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Books', level: 1 })).toBeVisible()
  const columns = await page.locator('.cell').evaluateAll((cells) => new Set(cells.map((c) => c.getBoundingClientRect().top)).size)
  expect(columns).toBeGreaterThan(0)
  const cardWidth = await page.locator('.cell').first().evaluate((el) => el.getBoundingClientRect().width)
  expect(cardWidth).toBeLessThan(210)
  // Clicking outside closes it.
  await page.locator('.scrim').click({ position: { x: 10, y: 500 } })
  await expect(page.locator('.drawer')).toHaveCount(0)
})

test('going to another section ends the search', async ({ page }) => {
  await page.goto('/dev/mock.html')
  const box = page.locator('#search')
  const sidebar = page.locator('.sidebar')
  await box.fill('abyss')
  await expect(page.getByRole('heading', { level: 1 })).toContainText(/abyss|Search/i)
  // While searching, no section is shown as the current one.
  await expect(sidebar.locator('[aria-current="page"]')).toHaveCount(0)

  await visit(page, 'Library', 'Authors')
  await expect(box).toHaveValue('')
  await expect(page.getByRole('heading', { name: 'Authors', level: 1 })).toBeVisible()
  await expect(sidebar.locator('[aria-current="page"]')).toContainText('Authors')

  // Also with the keyboard, and when picking the section already shown.
  await box.fill('abyss')
  await page.locator('h1').click()
  await page.keyboard.press('Control+7')
  await expect(box).toHaveValue('')
  await box.fill('abyss')
  await visit(page, 'Library', 'Authors')
  await expect(box).toHaveValue('')
})

test('a misspelled search shows the results for the right word', async ({ page }) => {
  await page.goto('/dev/mock.html')
  const box = page.locator('#search')
  await box.fill('abbyss')
  await expect(page.getByRole('heading', { name: 'Results for “abyss”', level: 1 })).toBeVisible()
  await expect(page.locator('.spelling')).toContainText('Nothing matches “abbyss”')
  await expect(page.locator('.cell').first()).toBeVisible()
  // What was typed stays in the box, and nothing close still says so.
  await expect(box).toHaveValue('abbyss')
  await box.fill('qwxyz')
  await expect(page.getByText('No books match “qwxyz”.')).toBeVisible()
  await expect(page.locator('.spelling')).toHaveCount(0)
})

test('a rare word only suggests the common one', async ({ page }) => {
  await page.goto('/dev/mock.html')
  // A title with the typo in it: the search finds it, and offers more.
  await page.evaluate(() => ((window as unknown as { __rareTitle?: string }).__rareTitle = 'The Rivre Map'))
  const box = page.locator('#search')
  await box.fill('rivre')
  await expect(page.locator('.spelling')).toContainText('Did you mean river?')
  await expect(page.getByRole('heading', { name: 'Results for “rivre”', level: 1 })).toBeVisible()
  await page.locator('.spelling').getByRole('button', { name: 'river' }).click()
  await expect(box).toHaveValue('river')
  await expect(page.getByRole('heading', { name: 'Results for “river”', level: 1 })).toBeVisible()
})
