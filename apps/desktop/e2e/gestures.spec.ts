import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'
import { choose, openPanel } from './settings'

const rest = (page: Page) => page.waitForTimeout(260)
const side = (page: Page, button: number) => page.evaluate((b) => window.dispatchEvent(new MouseEvent('mouseup', { button: b, cancelable: true })), button)

async function swipe(page: Page, dx: number, dy = 0) {
  for (let i = 0; i < 10; i++) await page.mouse.wheel(dx, dy)
  await rest(page)
}

async function openBook(page: Page, format: string) {
  await visit(page, 'Library', 'Formats')
  await page.locator('.tile', { hasText: format }).click()
  await page.locator('.cell .card').first().dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader).toBeVisible()
  await page.mouse.move(640, 400)
  return reader
}

test('a comic turns with the wheel, two fingers and the side buttons', async ({ page }) => {
  await page.goto('/dev/mock.html')
  const reader = await openBook(page, 'CBZ')
  const at = (n: number) => expect(reader.locator('header')).toContainText(`Page ${n} of 7`)
  await at(1)
  await page.mouse.wheel(0, 120)
  await at(2)
  await rest(page)
  await swipe(page, -30)
  await at(1)
  await side(page, 4)
  await at(2)
  await side(page, 3)
  await at(1)
})

test('a book of text turns and changes its size', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openBook(page, 'EPUB')
  const place = () => page.evaluate(() => (window as unknown as { __calls: { cmd: string; args: { percent: number } }[] }).__calls.filter((c) => c.cmd === 'set_progress').at(-1)?.args.percent)
  await expect.poll(() => page.frames().length).toBeGreaterThan(1)
  await page.waitForTimeout(800)
  const before = (await place()) ?? 0
  await page.mouse.wheel(0, 120)
  await rest(page)
  await page.mouse.wheel(0, 120)
  await expect.poll(place).toBeGreaterThan(before)
  await page.keyboard.down('Control')
  await page.mouse.wheel(0, -120)
  await page.keyboard.up('Control')
  const size = () => page.evaluate(() => (window as unknown as { __calls: { cmd: string; args: { value: { fontSize: number } } }[] }).__calls.filter((c) => c.cmd === 'set_reader_settings').at(-1)?.args.value.fontSize)
  await expect.poll(size).toBeGreaterThan(100)
})

test('each gesture can be tried, changed and turned off', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Touchpad & mouse')
  const pad = page.getByRole('group', { name: 'Try your gestures here' })
  await pad.hover()
  await swipe(page, -60)
  await expect(pad).toContainText('Two fingers: back')
  await expect(page.getByRole('heading', { name: 'Touchpad & mouse' })).toBeVisible() // it only tries
  await page.locator('label', { hasText: 'Slide the other way round' }).click()
  await pad.hover()
  await swipe(page, -60)
  await expect(pad).toContainText('Two fingers: forward')

  await page.locator('label', { hasText: 'Scrolling turns the page' }).click()
  await choose(page.getByRole('combobox', { name: 'Side buttons of the mouse' }), 'Back to the library')
  await choose(page.getByRole('combobox', { name: 'A click at the sides turns the page' }), 'Nothing')
  const reader = await openBook(page, 'CBZ')
  await page.mouse.wheel(0, 120)
  await page.mouse.click(1200, 400)
  await rest(page)
  await expect(reader.locator('header')).toContainText('Page 1 of 7')
  await side(page, 3)
  await expect(reader).toHaveCount(0)
})
