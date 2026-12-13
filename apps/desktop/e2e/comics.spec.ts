import { expect, test, type Page } from '@playwright/test'

async function openComic(page: Page) {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: /Formats/ }).click()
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
  await page.getByRole('button', { name: /Formats/ }).click()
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
