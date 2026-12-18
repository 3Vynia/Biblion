import { expect, test } from '@playwright/test'
import { visit } from './menu'

test('the stats screen shows a month, a week or a year, and goals', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: 'Stats', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Reading stats', level: 1 })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Month', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.locator('.month-big .mday').first()).toBeVisible()

  // Goals: books a year, minutes a day, pages a week.
  await page.getByRole('button', { name: /^Goal: Books in/ }).click()
  await page.getByLabel(/Books to finish in/).fill('50')
  await page.getByRole('button', { name: 'Save goal' }).click()
  await expect(page.getByRole('meter', { name: /^Books in/ })).toHaveAttribute('aria-valuemax', '50')
  await page.getByRole('button', { name: 'Goal: Every day' }).click()
  await page.getByLabel('Minutes a day').fill('30')
  await page.getByRole('button', { name: 'Save goal' }).click()
  await expect(page.locator('.ring-text')).toContainText('of 30 min')

  await page.getByRole('button', { name: 'Week', exact: true }).click()
  await expect(page.locator('.wday')).toHaveCount(7)
  await expect(page.locator('.goal-line')).toContainText('30 min')

  await page.getByRole('button', { name: 'Year', exact: true }).click()
  await expect(page.locator('.mini')).toHaveCount(12)
  await page.getByRole('button', { name: 'Show table' }).click()
  await expect(page.locator('table tbody tr')).toHaveCount(12)

  // Earlier years can be browsed, later ones not; a month opens from the year.
  await expect(page.getByRole('button', { name: 'Later' })).toBeDisabled()
  await page.getByRole('button', { name: 'Earlier' }).click()
  await page.locator('.mini').nth(2).click()
  await expect(page.getByRole('button', { name: 'Month', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: 'Today' }).click()
  await expect(page.getByRole('button', { name: 'Today' })).toHaveCount(0)
})

test('reading time can be put right, asking first', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: 'Stats', exact: true }).click()
  await page.getByRole('button', { name: 'Year', exact: true }).click()
  const before = await page.locator('.hero').getAttribute('aria-label')
  await page.getByRole('button', { name: 'Correct time' }).click()
  const panel = page.getByRole('complementary', { name: 'Correct reading time' })
  const first = panel.locator('.entry').first()
  const title = (await first.locator('strong').textContent())!
  await first.getByLabel(`Minutes of “${title}”`).fill('2')
  await first.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('alertdialog')).toContainText('2 min')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Change time' }).click()
  await expect(first.getByLabel(`Minutes of “${title}”`)).toHaveValue('2')
  await first.getByRole('button', { name: `Remove the reading of “${title}”` }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove' }).click()
  await page.keyboard.press('Escape')
  await expect(panel).toHaveCount(0)
  await expect(page.locator('.hero')).not.toHaveAttribute('aria-label', before!)
})

test('reading a book logs the pages turned', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader.getByText(/^Page 1 of/)).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowRight')
  await page.waitForTimeout(500)
  await page.keyboard.press('Escape')
  await expect(reader).toHaveCount(0)
  const logged = await page.evaluate(() =>
    (window as unknown as { __calls: { cmd: string; args: { pages: number; day: string } }[] }).__calls.filter((c) => c.cmd === 'log_reading'),
  )
  expect(logged.reduce((n, c) => n + c.args.pages, 0)).toBeGreaterThanOrEqual(1)
  expect(logged[0].args.day).toMatch(/^\d{4}-\d{2}-\d{2}$/)
})
