import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'
import { openPanel } from './settings'

async function openPdf(page: Page) {
  const ranges: string[] = []
  page.on('request', (r) => r.url().includes('sample.pdf') && ranges.push(r.headers()['range'] ?? 'none'))
  await page.goto('/dev/mock.html')
  await visit(page, 'Library', 'Formats')
  await page.locator('.tile', { hasText: 'PDF' }).click()
  await page.locator('.cell .card').first().dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader.locator('.page canvas').first()).toBeVisible()
  await expect(reader.locator('.sub')).toHaveText('Page 1 of 5')
  return { reader, ranges }
}

const calls = (page: Page, cmd: string) =>
  page.evaluate(
    (c) => (window as unknown as { __calls: { cmd: string; args: Record<string, unknown> }[] }).__calls.filter((x) => x.cmd === c),
    cmd,
  )

/** Selects the word "keeper" on the first page. */
async function selectKeeper(page: Page) {
  await page.evaluate(() => {
    const span = [...document.querySelectorAll('.textLayer span')].find((s) => s.textContent?.includes('keeper'))!
    const text = span.firstChild!
    const at = text.textContent!.indexOf('keeper')
    const range = document.createRange()
    range.setStart(text, at)
    range.setEnd(text, at + 'keeper'.length)
    getSelection()!.removeAllRanges()
    getSelection()!.addRange(range)
    document.querySelector('.scroller')!.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }))
  })
}

test('reads the PDF in ranges, renders text and makes a cover', async ({ page }) => {
  const { reader, ranges } = await openPdf(page)
  expect(ranges.length).toBeGreaterThan(0)
  expect(ranges.every((r) => r.startsWith('bytes='))).toBe(true)
  await expect(reader.locator('.page .textLayer span').first()).toBeAttached()
  await expect.poll(async () => (await calls(page, 'set_cover')).length).toBe(1)
})

test('outline, search, zoom and progress', async ({ page }) => {
  const { reader } = await openPdf(page)
  await page.getByRole('button', { name: 'Contents' }).click()
  await page.getByRole('button', { name: 'Chapter Three' }).click()
  await expect(reader.locator('.sub')).toHaveText('Page 3 of 5')
  await expect.poll(async () => (await calls(page, 'set_progress')).at(-1)?.args.locator).toBe('page:2')

  await page.getByRole('button', { name: 'Search in document' }).click()
  await page.getByPlaceholder('Search in this document').fill('logbook')
  await page.keyboard.press('Enter')
  await expect(reader.locator('.hit-row')).toHaveCount(1)
  await expect(reader.locator('.hit-row')).toContainText('Page 3')
  await expect(reader.locator('.textLayer .hit').first()).toBeAttached()

  const zoom = reader.locator('.zoom-value')
  const before = await zoom.textContent()
  await page.getByRole('button', { name: 'Zoom in' }).click()
  await expect(zoom).not.toHaveText(before!)
  await expect(reader.locator('.sub')).toHaveText('Page 3 of 5')
})

test('selected text can be highlighted, copied and looked up', async ({ page }) => {
  const { reader } = await openPdf(page)
  await reader.locator('.page .textLayer span').first().waitFor({ state: 'attached' })
  await selectKeeper(page)
  const menu = page.getByRole('toolbar', { name: 'Selection' })
  await expect(menu.getByRole('button', { name: 'Define' })).toBeVisible()
  await expect(menu.getByRole('button', { name: /Highlight in/ })).toHaveCount(5)
  await menu.getByRole('button', { name: 'Define' }).click()
  await expect(page.getByRole('dialog', { name: 'Definition of keeper' })).toContainText('A person who looks after')
})

test('PDFs without a cover get one in the background', async ({ page }) => {
  await page.addInitScript(() => ((window as unknown as { __mockCoverQueue: boolean }).__mockCoverQueue = true))
  await page.goto('/dev/mock.html')
  // A finished scan starts the job; trigger one from Settings.
  await openPanel(page, 'Library')
  await page.getByRole('button', { name: 'Scan now' }).click()
  await expect.poll(async () => (await calls(page, 'set_cover')).length, { timeout: 20_000 }).toBeGreaterThan(3)
})

test('highlights, notes, areas and bookmarks stay on the page and in Notes', async ({ page }) => {
  const { reader } = await openPdf(page)
  await reader.locator('.page .textLayer span').first().waitFor({ state: 'attached' })
  await selectKeeper(page)
  await page.getByRole('button', { name: 'Highlight in green' }).click()
  const line = reader.locator('[data-page="0"] .marks .line')
  await expect(line).toHaveCount(1)
  const [mark, word] = await Promise.all([
    line.boundingBox(),
    page.evaluate(() => {
      const span = [...document.querySelectorAll('.textLayer span')].find((s) => s.textContent?.includes('keeper'))!
      const range = document.createRange()
      const at = span.textContent!.indexOf('keeper')
      range.setStart(span.firstChild!, at)
      range.setEnd(span.firstChild!, at + 6)
      return range.getBoundingClientRect().toJSON() as DOMRect
    }),
  ])
  expect(Math.abs(mark!.x - word.x)).toBeLessThan(2)
  expect(Math.abs(mark!.y - word.y)).toBeLessThan(2)
  expect(Math.abs(mark!.width - word.width)).toBeLessThan(3)

  // A click on it opens its card.
  await page.mouse.click(word.x + word.width / 2, word.y + word.height / 2)
  const card = page.getByRole('dialog', { name: 'Highlight', exact: true })
  await expect(card).toContainText('keeper')
  await card.getByRole('button', { name: 'Add a note' }).click()
  await card.getByPlaceholder('Write a note…').fill('Who is it?')
  await card.getByRole('button', { name: 'Save' }).click()
  await card.getByRole('button', { name: 'Close' }).click()
  await expect(reader.locator('.marks .note')).toHaveCount(1)

  // An area, with a drag.
  await page.keyboard.press('s')
  const box = (await reader.locator('[data-page="0"]').boundingBox())!
  await page.mouse.move(box.x + box.width * 0.2, box.y + 200)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width * 0.5, box.y + 300, { steps: 4 })
  await page.mouse.up()
  await expect(reader.locator('.marks .pending')).toHaveCount(1)
  await page.getByRole('button', { name: 'Highlight in pink' }).click()
  await expect(reader.locator('.marks .area')).toHaveCount(1)
  const saved = (await calls(page, 'add_annotation')).at(-1)!.args.annotation as { locator: string; text: string }
  expect(saved.text).toBe('')
  expect(saved.locator).toMatch(/^page:0@(19|20)\d\d,\d+,(29|30)\d\d,\d+$/)

  // A bookmark on another page.
  await reader.locator('.scroller').focus().catch(() => {})
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowRight')
  await expect(reader.locator('.sub')).toHaveText('Page 3 of 5')
  await page.keyboard.press('b')
  await expect(page.getByRole('button', { name: 'Remove bookmark' })).toHaveAttribute('aria-pressed', 'true')
  await expect(reader.locator('[data-page="2"] .ribbon')).toBeVisible()

  // Everything is in the panel, and goes back to its place.
  await page.keyboard.press('n')
  const panel = reader.getByRole('complementary', { name: 'Notes' })
  await expect(panel).toContainText('Highlights 2')
  await expect(panel).toContainText('Marked area')
  await panel.getByText('keeper').click()
  await expect(reader.locator('.sub')).toHaveText('Page 1 of 5')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')

  await visit(page, 'My reading', 'Notes')
  await expect(page.locator('article', { hasText: 'Bookmark' })).toContainText('Page 3')
  await expect(page.locator('article', { hasText: 'Who is it?' })).toContainText('keeper')
  await page.locator('article', { hasText: 'Bookmark' }).getByTitle('Open the book here').click()
  await expect(page.getByRole('dialog', { name: /^Reading/ }).locator('.sub')).toHaveText('Page 3 of 5')
})

test('the reading guide follows the lines of a PDF', async ({ page }) => {
  const { reader } = await openPdf(page)
  await reader.getByRole('button', { name: 'View settings' }).click()
  await reader.getByRole('switch', { name: /^Reading guide/ }).click()
  await reader.getByRole('button', { name: 'View settings' }).click()
  await reader.locator('.textLayer span').first().hover()
  const band = reader.locator('.guide')
  await expect(band).toBeVisible()
  const at = async () => (await band.boundingBox())!.y
  const before = await at()
  await page.keyboard.press('ArrowDown')
  await expect.poll(at).toBeGreaterThan(before + 4)
})

test('a double click where a page has no text opens it large', async ({ page }) => {
  const { reader } = await openPdf(page)
  await reader.locator('.page').first().dblclick({ position: { x: 6, y: 6 } })
  const viewer = page.getByRole('dialog', { name: 'Page 1' })
  await expect(viewer.locator('img')).toBeVisible()
  await viewer.getByRole('button', { name: 'Zoom in' }).click()
  await expect(viewer.getByText('140%')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(viewer).toHaveCount(0)
  await expect(reader).toBeVisible()
})

test('on a scanned page without text the guide follows freely', async ({ page }) => {
  const { reader } = await openPdf(page)
  await reader.getByRole('button', { name: 'View settings' }).click()
  await reader.getByRole('switch', { name: /^Reading guide/ }).click()
  await reader.getByRole('button', { name: 'View settings' }).click()
  // Like a scan: the pages keep their picture but have no text.
  await expect(reader.locator('.textLayer span').first()).toBeAttached()
  await page.evaluate(() => document.querySelectorAll('.textLayer').forEach((l) => l.replaceChildren()))
  const first = reader.locator('.page').first()
  await first.hover({ position: { x: 200, y: 150 } })
  const band = reader.locator('.guide')
  await expect(band).toBeVisible()
  const at = async () => (await band.boundingBox())!.y
  const before = await at()
  await page.keyboard.press('ArrowDown')
  await expect.poll(at).toBeGreaterThan(before + 10)
})
