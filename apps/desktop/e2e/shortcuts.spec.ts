import { expect, test } from '@playwright/test'

test.beforeEach(async ({ page }) => {
  await page.goto('/dev/mock.html')
  await expect(page.getByRole('button', { name: /^Books/ })).toBeVisible()
})

test('? shows every shortcut, Esc hides them', async ({ page }) => {
  await page.keyboard.press('Shift+?')
  const sheet = page.getByRole('dialog', { name: 'Keyboard shortcuts' })
  await expect(sheet).toBeVisible()
  await expect(sheet).toContainText('Move between books')
  await page.keyboard.press('Escape')
  await expect(sheet).toHaveCount(0)
  await page.keyboard.press('F1')
  await expect(sheet).toBeVisible()
})

test('Ctrl+number jumps to sections, / and Ctrl+F search the screen, Ctrl+K the library', async ({ page }) => {
  await page.keyboard.press('Control+6')
  await expect(page.getByRole('heading', { name: 'Reading stats', level: 1 })).toBeVisible()
  await page.keyboard.press('Control+,')
  await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible()
  await page.keyboard.press('Control+2')
  // "/" and Ctrl+F search the screen; once more, the whole library. Ctrl+K goes straight there.
  const own = page.getByRole('searchbox', { name: 'Search in Books' })
  await page.keyboard.press('/')
  await expect(own).toBeFocused()
  await page.keyboard.press('Control+f')
  await expect(page.locator('#search')).toBeFocused()
  await page.keyboard.press('Escape')
  await page.keyboard.press('Control+k')
  await expect(page.locator('#search')).toBeFocused()
  // Typing "/" or "?" in the search box is just text.
  await page.keyboard.type('a/b?')
  await expect(page.locator('#search')).toHaveValue('a/b?')
  await expect(page.getByRole('dialog', { name: 'Keyboard shortcuts' })).toHaveCount(0)
})

test('arrows move through the grid and Enter reads', async ({ page }) => {
  await page.keyboard.press('Control+2')
  const cards = page.locator('.cell .card')
  await cards.first().click()
  await expect(page.getByRole('complementary', { name: 'Book details' })).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await expect(page.locator('[data-index="1"]')).toBeFocused()
  const second = await page.locator('[data-index="1"]').getAttribute('title')
  // The open details follow the cursor.
  await expect(page.getByRole('complementary', { name: 'Book details' })).toContainText(second!)
  await page.keyboard.press('ArrowDown')
  await expect.poll(async () => Number(await page.locator('.card:focus').getAttribute('data-index'))).toBeGreaterThan(1)
  await page.keyboard.press('End')
  await expect(page.locator('[data-index="2999"]')).toBeFocused()
  await page.keyboard.press('Home')
  await expect(page.locator('[data-index="0"]')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible()
})

test('reader keys open panels, hide the bars and size the text', async ({ page }) => {
  await page.keyboard.press('Control+2')
  await page.locator('.cell .card').first().dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader.getByText(/^Page 1 of/)).toBeVisible()
  await page.keyboard.press('t')
  await expect(reader.getByRole('button', { name: 'Contents' })).toHaveClass(/\bon\b/)
  await page.keyboard.press('Escape')
  await expect(reader.getByRole('button', { name: 'Contents' })).not.toHaveClass(/\bon\b/)
  await page.keyboard.press('h')
  await expect(reader.locator('header')).toHaveClass(/hidden/)
  await page.keyboard.press('h')
  await page.keyboard.press('Control+=')
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as { __calls: { cmd: string; args: { value: { fontSize: number } } }[] }).__calls
          .filter((c) => c.cmd === 'set_reader_settings')
          .at(-1)?.args.value.fontSize,
      ),
    )
    .toBe(110)
  await page.keyboard.press('Shift+?')
  await expect(page.getByRole('dialog', { name: 'Keyboard shortcuts' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(reader).toBeVisible()
})

test('each screen has its own search, and the library search can stay hidden until Ctrl+K', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: /^Authors/ }).click()
  const own = page.getByRole('searchbox', { name: 'Search authors' })
  await own.fill('guin') // anywhere in the name
  await expect(page.locator('.entry')).toHaveCount(1)
  await expect(page.locator('.entry')).toContainText('David Le Guin')
  await own.press('Escape')
  await expect(own).toHaveValue('')

  await page.getByRole('button', { name: /^Favourites/ }).click()
  await page.getByRole('searchbox', { name: 'Search in Favourites' }).fill('river')
  await expect.poll(() =>
    page.evaluate(() => (window as unknown as { __calls: { cmd: string; args: { query?: { text?: string; favorites_only?: boolean } } }[] }).__calls.findLast((c) => c.cmd === 'list_books')?.args.query),
  ).toMatchObject({ text: 'river', favorites_only: true })

  await page.getByRole('button', { name: /^Settings/ }).first().click()
  await page.locator('label', { hasText: 'Library search always visible' }).click()
  const bar = page.locator('.topbar')
  await expect(bar).toHaveClass(/tucked/)
  await page.keyboard.press('Control+k')
  await expect(page.locator('#search')).toBeFocused()
  await expect(bar).not.toHaveClass(/tucked/)
  await page.keyboard.press('Escape')
  await expect(bar).toHaveClass(/tucked/)
})
