import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'

async function openComic(page: Page) {
  await page.goto('/dev/mock.html')
  await visit(page, 'Library', 'Formats')
  await page.locator('.tile', { hasText: 'CBZ' }).click()
  await page.locator('.cell .card').first().dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader).toBeVisible()
  await expect(reader.locator('header')).toContainText('Page 1 of 7')
  return reader
}

const progressCalls = (page: Page) =>
  page.evaluate(() =>
    (window as unknown as { __calls: { cmd: string; args: { locator: string } }[] }).__calls
      .filter((c) => c.cmd === 'set_progress')
      .map((c) => c.args.locator),
  )

test('pages turn as spreads after the cover and progress is saved', async ({ page }) => {
  const reader = await openComic(page)
  await expect(reader.locator('.spread img')).toHaveCount(1) // the cover is alone
  await page.keyboard.press('ArrowRight')
  await expect(reader.locator('header')).toContainText('Page 2 of 7')
  await expect(reader.locator('.spread img')).toHaveCount(2) // wide window: two pages
  await expect.poll(async () => (await progressCalls(page)).at(-1)).toBe('page:1')
  await page.keyboard.press('End')
  await expect(reader.locator('header')).toContainText('Page 7 of 7')
  await page.keyboard.press('Home')
  await expect(reader.locator('header')).toContainText('Page 1 of 7')
})

test('manga mode turns pages right to left; strip mode shows every page', async ({ page }) => {
  const reader = await openComic(page)
  await page.getByRole('button', { name: 'Comic settings' }).click()
  await page.getByRole('button', { name: 'Manga (right to left)' }).click()
  await page.getByRole('button', { name: 'Comic settings' }).click()
  await page.keyboard.press('ArrowLeft')
  await expect(reader.locator('header')).toContainText('Page 2 of 7')
  await expect(reader.locator('.spread')).toHaveClass(/rtl/)
  await page.keyboard.press('ArrowRight')
  await expect(reader.locator('header')).toContainText('Page 1 of 7')

  await page.getByRole('button', { name: 'Comic settings' }).click()
  await page.getByRole('button', { name: 'Strip', exact: true }).click()
  await expect(reader.locator('.strip-page')).toHaveCount(7)
})

test('a double click opens the book in a narrow window too', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 760 })
  await openComic(page)
  await page.keyboard.press('Escape')
  // A single click still shows the details, and a click outside closes them.
  const details = page.getByRole('complementary', { name: 'Book details' })
  if (await details.count()) await page.keyboard.press('Escape')
  await page.locator('.cell .card').first().click()
  await expect(details).toBeVisible()
  await page.locator('.scrim').click({ position: { x: 300, y: 400 } })
  await expect(details).toHaveCount(0)
})

test('a page that does not load is asked for again, and can be tried by hand', async ({ page }) => {
  let failures = 1
  await page.route(/comic\/0\.jpg/, (route) => (failures-- > 0 ? route.abort() : route.continue()))
  const reader = await openComic(page)
  await expect(reader.locator('.spread img')).toHaveJSProperty('complete', true)
  await expect.poll(() => reader.locator('.spread img').evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0)

  failures = 3
  await page.reload()
  await openComic(page)
  await expect(reader.getByText('Page 1 could not be read.')).toBeVisible()
  await reader.getByRole('button', { name: 'Try again' }).click()
  await expect.poll(() => reader.locator('.spread img').evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0)
  await expect(reader.locator('header')).toContainText('Page 1 of 7')
})

test('comics and PDF files have their own settings', async ({ page }) => {
  const reader = await openComic(page)
  await page.getByRole('button', { name: 'Comic settings' }).click()
  const panel = reader.getByRole('complementary', { name: 'Comic settings' })
  await panel.getByRole('button', { name: 'Night theme' }).click()
  await panel.getByRole('slider', { name: 'Brightness' }).focus()
  await page.keyboard.press('ArrowLeft')
  await expect(panel).toContainText('95%')
  await expect(reader.locator('header')).toContainText('Page 1 of 7') // the arrow moved the slider, not the page
  await expect(reader.locator('.spread img').first()).toHaveCSS('filter', 'brightness(0.95)')
  await panel.getByRole('button', { name: 'Ink' }).click()
  await expect(reader.locator('.spread img').first()).toHaveCSS('filter', 'grayscale(1) contrast(1.2) brightness(0.95)')
  await panel.getByRole('button', { name: 'Strip', exact: true }).click()
  await panel.getByRole('button', { name: 'Narrow' }).click()
  await panel.getByRole('button', { name: 'Small gap' }).click()
  await expect.poll(() => reader.locator('.strip-page').first().evaluate((e) => e.clientWidth)).toBe(620)

  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await visit(page, 'Library', 'Formats')
  await page.locator('.tile', { hasText: 'PDF' }).click()
  await page.locator('.cell .card').first().dblclick()
  const pdf = page.getByRole('dialog', { name: /^Reading/ })
  await expect(pdf.locator('canvas').first()).toBeVisible()
  await expect(pdf.locator('canvas').first()).toHaveCSS('filter', 'none')
  await page.getByRole('button', { name: 'View settings' }).click()
  // The background leaves the pages as they are; their colour is a choice of its own.
  const canvas = pdf.locator('canvas').first()
  const around = await pdf.evaluate((e) => getComputedStyle(e).backgroundColor)
  await pdf.getByRole('button', { name: 'Console theme' }).click()
  await expect(canvas).toHaveCSS('filter', 'none')
  expect(await pdf.evaluate((e) => getComputedStyle(e).backgroundColor)).not.toBe(around)
  await pdf.getByRole('button', { name: 'Inverted' }).click()
  await expect(canvas).toHaveCSS('filter', 'invert(0.9) hue-rotate(180deg)')
  await pdf.getByRole('button', { name: 'Whole page' }).click()
  await pdf.getByRole('button', { name: 'No gap' }).click()
  const saved = () =>
    page.evaluate(() => (window as unknown as { __calls: { cmd: string; args: { value: unknown } }[] }).__calls.filter((c) => c.cmd === 'set_reader_settings').at(-1)?.args.value)
  await expect.poll(saved).toMatchObject({ theme: 'day', comicTheme: 'night', comicColor: 'ink', comicBrightness: 95, comicMode: 'strip', scanMode: 'pages', pdfTheme: 'console', pdfColor: 'inverted', pdfFit: 'page', pdfGap: 'none' })
  await pdf.getByRole('button', { name: 'Reset to defaults' }).click()
  await expect.poll(saved).toMatchObject({ comicTheme: 'night', comicColor: 'ink', pdfTheme: 'day', pdfColor: 'original', pdfFit: 'width', pdfGap: 'small' })
})

test('the strip keeps in memory only the pages near the screen', async ({ page }) => {
  const reader = await openComic(page)
  await page.getByRole('button', { name: 'Comic settings' }).click()
  await page.getByRole('button', { name: 'Strip', exact: true }).click()
  await page.keyboard.press('Escape')
  const images = reader.locator('.strip-page img')
  await expect(images.first()).toBeVisible()
  expect(await images.count()).toBeLessThan(5)
  await page.keyboard.press('End')
  await expect(reader.locator('[data-page="6"] img')).toBeVisible()
  await expect(reader.locator('[data-page="0"] img')).toHaveCount(0)
})

test('areas, notes and bookmarks on a comic', async ({ page }) => {
  const reader = await openComic(page)
  const image = reader.locator('.spread img').first()
  await expect.poll(() => image.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0)
  await page.getByRole('button', { name: 'Mark an area' }).click()
  await expect(reader.getByText('Drag over the page to mark an area')).toBeVisible()
  const box = (await image.boundingBox())!
  await page.mouse.move(box.x + box.width * 0.25, box.y + box.height * 0.4)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width * 0.75, box.y + box.height * 0.6, { steps: 4 })
  await page.mouse.up()
  const menu = page.getByRole('toolbar', { name: 'Selection' })
  await expect(menu.getByRole('button', { name: 'Copy' })).toHaveCount(0)
  await menu.getByRole('button', { name: 'Note' }).click()
  const card = page.getByRole('dialog', { name: 'Highlight', exact: true })
  await expect(card).toContainText('Marked area · Page 1')
  await card.getByPlaceholder('Write a note…').fill('Great panel')
  await card.getByRole('button', { name: 'Save' }).click()
  await card.getByRole('button', { name: 'Close' }).click()

  const area = reader.locator('.marks .area')
  const mark = (await area.boundingBox())!
  expect(Math.abs(mark.x - (box.x + box.width * 0.25))).toBeLessThan(3)
  expect(Math.abs(mark.height - box.height * 0.2)).toBeLessThan(4)
  // A click on the area opens it and does not turn the page.
  await page.mouse.click(mark.x + 10, mark.y + 10)
  await expect(card).toContainText('Great panel')
  await expect(reader.locator('header')).toContainText('Page 1 of 7')
  await card.getByRole('button', { name: 'Close' }).click()

  // The same area in the strip, over the same piece of the picture.
  await page.keyboard.press('a')
  await page.getByRole('button', { name: 'Strip', exact: true }).click()
  await page.keyboard.press('Escape')
  const page0 = reader.locator('[data-page="0"]')
  await expect(page0.locator('.marks .area')).toBeVisible()
  const [inStrip, whole] = [(await page0.locator('.marks .area').boundingBox())!, (await page0.boundingBox())!]
  expect(inStrip.width / whole.width).toBeCloseTo(0.5, 1)

  await page.keyboard.press('b')
  await expect(page0.locator('.ribbon')).toBeVisible()
  await page.keyboard.press('b')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove bookmark' }).click()
  await expect(page0.locator('.ribbon')).toHaveCount(0)
  await page.keyboard.press('End')
  await page.keyboard.press('n')
  await reader.getByRole('complementary', { name: 'Notes' }).getByText('Great panel').click()
  await expect(reader.locator('header')).toContainText('Page 1 of 7')
})

test('at the end of a chapter the next one opens without leaving the reader', async ({ page }) => {
  await page.goto('/dev/mock.html?manga')
  await visit(page, 'Library', 'Series')
  await page.getByText('Blame! Master Edition', { exact: true }).first().click()
  await page.locator('.cell .card').first().dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader.locator('header')).toContainText('Tomo 1')
  await expect(reader.locator('.chapter-card')).toHaveCount(0)
  await page.keyboard.press('End')
  const card = reader.locator('.chapter-card')
  await expect(card).toContainText('Blame! Master Edition Tomo 2')
  // Turning past the last page asks once, then goes on.
  await page.keyboard.press('ArrowRight')
  await expect(card).toHaveClass(/offered/)
  await page.keyboard.press('ArrowRight')
  await expect(reader.locator('header')).toContainText('Tomo 2')
  await expect(reader.locator('header')).toContainText('Page 1 of')
  await reader.locator('.chapter-card').waitFor({ state: 'detached' })
  await page.keyboard.press('End')
  await reader.getByRole('button', { name: 'Continue' }).click()
  await expect(reader.locator('header')).toContainText('Tomo 3')
  await page.keyboard.press('End')
  await expect(reader.locator('.chapter-card')).toHaveCount(0) // the last one
})

test('turning back from the first page offers the volume before', async ({ page }) => {
  await page.goto('/dev/mock.html?manga')
  await visit(page, 'Library', 'Series')
  await page.getByText('Blame! Master Edition', { exact: true }).first().click()
  await page.locator('.cell .card').nth(1).dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader.locator('header')).toContainText('Tomo 2')
  await expect(reader.locator('.chapter-card')).toHaveCount(0) // nothing at the start until asked
  await page.keyboard.press('ArrowLeft')
  await expect(reader.locator('.chapter-card.prev')).toContainText('Tomo 1')
  await page.keyboard.press('ArrowLeft')
  await expect(reader.locator('header')).toContainText('Tomo 1')
})

const lastProgress = (page: Page) =>
  page.evaluate(() => {
    const calls = (window as unknown as { __calls: { cmd: string; args: { percent: number; finished: boolean } }[] }).__calls.filter((c) => c.cmd === 'set_progress')
    const a = calls.at(-1)?.args
    return a ? { percent: a.percent, finished: a.finished } : null
  })

test('the last spread and the bottom of the strip finish the comic', async ({ page }) => {
  const reader = await openComic(page)
  // Turning, not jumping: the last spread keeps its first page, not the last.
  for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowRight')
  await expect(reader.locator('.spread img')).toHaveCount(2)
  await expect.poll(() => lastProgress(page)).toEqual({ percent: 1, finished: true })

  await page.keyboard.press('Home')
  await expect.poll(() => lastProgress(page)).toEqual({ percent: 0, finished: false })
  await page.getByRole('button', { name: 'Comic settings' }).click()
  await page.getByRole('button', { name: 'Strip', exact: true }).click()
  await page.getByRole('button', { name: 'Comic settings' }).click()
  // A short last page never reaches the top of the screen: the bottom is the end.
  await reader.locator('.strip-page').last().evaluate((el) => ((el as HTMLElement).style.height = '80px'))
  await reader.locator('.strip').evaluate((el) => el.scrollTo(0, el.scrollHeight))
  await expect(reader.locator('header')).toContainText('Page 7 of 7')
  await expect.poll(() => lastProgress(page)).toEqual({ percent: 1, finished: true })
})

test('a scanned book has a reading guide that follows the pointer and the arrows', async ({ page }) => {
  await page.goto('/dev/mock.html?more')
  await visit(page, 'Library', 'Formats')
  await page.locator('.tile', { hasText: 'DjVu' }).click()
  await page.locator('.cell .card').first().dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader.locator('header')).toContainText('Page 1')
  await expect(reader.locator('.guide')).toHaveCount(0)

  await page.keyboard.press('a')
  await reader.getByRole('switch', { name: 'Reading guide' }).click()
  await reader.locator('header').getByRole('button', { name: 'Comic settings' }).click()
  await expect(reader.getByRole('complementary', { name: 'Comic settings' })).toHaveCount(0)

  const img = reader.locator('.spread img').first()
  await expect(img).toBeVisible()
  const box = (await img.boundingBox())!
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 3)
  const band = reader.locator('.guide')
  await expect(band).toBeVisible()
  const before = (await band.boundingBox())!
  expect(before.width).toBeGreaterThan(box.width * 0.9)

  await page.keyboard.press('ArrowDown')
  await expect.poll(async () => (await band.boundingBox())!.y).toBeGreaterThan(before.y + 5)
  await expect(reader.locator('header')).toContainText('Page 1') // ↓ moves the band, not the page
})
