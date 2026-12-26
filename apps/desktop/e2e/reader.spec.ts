import { expect, test, type Frame, type Page } from '@playwright/test'
import { visit } from './menu'

/** Opens the first book (an EPUB served from dev/fixtures/sample.epub). */
async function openReader(page: Page): Promise<Frame> {
  await page.goto('/dev/mock.html')
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().dblclick()
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible()
  let frame: Frame | undefined
  await expect
    .poll(async () => {
      for (const f of page.frames()) {
        if (f.url().startsWith('blob:') && (await f.locator('p').count().catch(() => 0)) > 0) frame = f
      }
      return !!frame
    })
    .toBe(true)
  return frame!
}

/** Selects characters [from, to) of the first paragraph on the page. */
async function selectText(frame: Frame, to: number, from = 0) {
  await frame.evaluate(([n, start]) => {
    const p = document.querySelector('p')!
    const range = document.createRange()
    range.setStart(p.firstChild!, start)
    range.setEnd(p.firstChild!, n)
    const sel = document.getSelection()!
    sel.removeAllRanges()
    sel.addRange(range)
    document.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }))
  }, [to, from] as const)
}

test('highlight a passage, see it in Notes, then delete it after confirming', async ({ page }) => {
  const frame = await openReader(page)
  await selectText(frame, 20)
  await page.getByRole('button', { name: 'Highlight in green' }).click()

  await page.getByRole('button', { name: 'Highlights and bookmarks' }).click()
  const panel = page.getByRole('complementary', { name: 'Notes' })
  await expect(panel).toContainText('Highlights 1')
  await expect(panel).toContainText('The keeper kept a lo')

  await panel.locator('li').hover()
  await panel.getByRole('button', { name: 'Delete' }).click()
  await expect(page.getByRole('alertdialog')).toContainText('Delete this highlight?')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel' }).click()
  await expect(panel).toContainText('Highlights 1')

  await panel.locator('li').hover()
  await panel.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Delete highlight' }).click()
  await expect(panel).toContainText('Highlights 0')
})

test('a highlight with a note', async ({ page }) => {
  const frame = await openReader(page)
  await selectText(frame, 14)
  await page.getByRole('toolbar', { name: 'Selection' }).getByRole('button', { name: 'Note', exact: true }).click()
  await page.getByPlaceholder('Write a note…').fill('Lovely opening')
  await page.getByRole('button', { name: 'Save' }).click()
  await page.getByRole('button', { name: 'Highlights and bookmarks' }).click()
  await expect(page.getByRole('complementary', { name: 'Notes' })).toContainText('Lovely opening')
})

test('bookmark the page; removing it asks first', async ({ page }) => {
  await openReader(page)
  const button = page.getByRole('button', { name: 'Bookmark this page' })
  await button.click()
  const marked = page.getByRole('button', { name: 'Remove bookmark' })
  await expect(marked).toHaveAttribute('aria-pressed', 'true')

  await marked.click()
  await expect(page.getByRole('alertdialog')).toContainText('Remove this bookmark?')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove bookmark' }).click()
  await expect(page.getByRole('button', { name: 'Bookmark this page' })).toHaveAttribute('aria-pressed', 'false')
})

test('the Notes screen lists, filters, opens and deletes highlights', async ({ page }) => {
  const frame = await openReader(page)
  await selectText(frame, 20)
  await page.getByRole('button', { name: 'Highlight in pink' }).click()
  await page.getByRole('button', { name: 'Back to the library' }).click()

  await visit(page, 'My reading', 'Notes')
  const quote = page.locator('article.quote')
  await expect(quote).toHaveCount(1)
  await expect(quote).toContainText('The keeper kept a lo')

  // Colour and text filters.
  await page.getByRole('radio', { name: 'Blue' }).click()
  await expect(page.getByText('Nothing matches these filters.')).toBeVisible()
  await page.getByRole('radio', { name: 'Pink' }).click()
  await expect(quote).toHaveCount(1)
  await page.getByRole('radio', { name: 'Pink' }).click()
  await page.getByPlaceholder('Search quotes and notes').fill('windowsill')
  await expect(page.getByText('Nothing matches these filters.')).toBeVisible()
  await page.getByPlaceholder('Search quotes and notes').fill('keeper')
  await expect(quote).toHaveCount(1)

  // Opens the book at the quote.
  await quote.locator('.body').click()
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible()
  await page.getByRole('button', { name: 'Back to the library' }).click()

  // Deleting asks first.
  await quote.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel' }).click()
  await expect(quote).toHaveCount(1)
  await quote.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Delete highlight' }).click()
  await expect(quote).toHaveCount(0)
})

test('define a word: offline first, Wiktionary as a fallback', async ({ page }) => {
  const frame = await openReader(page)
  // "keeper" (characters 4–10 of "The keeper kept a logbook").
  await selectText(frame, 10, 4)
  await page.getByRole('toolbar', { name: 'Selection' }).getByRole('button', { name: 'Define' }).click()
  const card = page.getByRole('dialog', { name: 'Definition of keeper' })
  await expect(card).toContainText('A person who looks after something')
  await expect(card).toContainText('Test English Dictionary')
  await page.keyboard.press('Escape')
  await expect(card).toHaveCount(0)

  // "kept" is not in the offline dictionary, and nothing is asked online
  // until it is turned on.
  const define = async () => {
    await selectText(frame, 15, 11)
    await page.getByRole('toolbar', { name: 'Selection' }).getByRole('button', { name: 'Define' }).click()
  }
  await define()
  await expect(page.getByRole('dialog', { name: 'Definition of kept' })).toContainText('or turn on online lookups in Online services')
  await page.keyboard.press('Escape')
  await page.evaluate(async () => {
    const path = '/src/lib/uiSettings.svelte.ts'
    const { ui } = await import(path)
    ui.update({ onlineWords: true })
  })
  await define()
  const online = page.getByRole('dialog', { name: 'Definition of kept' })
  await expect(online).toContainText('A test sense of kept.')
  await expect(online).toContainText('Wiktionary')
  await expect(online.locator('b, i')).toHaveCount(0)
})

test('dictionary markup becomes readable lines', async ({ page }) => {
  const frame = await openReader(page)
  await selectText(frame, 25, 18)
  await page.getByRole('toolbar', { name: 'Selection' }).getByRole('button', { name: 'Define' }).click()
  const text = page.getByRole('dialog', { name: 'Definition of logbook' }).locator('.definition')
  await expect(text).toBeVisible()
  expect(await text.textContent()).toBe(
    '/x/\nnoun\nA book of records.\ndiario\n1. First sense.\n• bitácora\n2. registro',
  )
})

test('long selections offer no Define button', async ({ page }) => {
  const frame = await openReader(page)
  await selectText(frame, 25)
  const menu = page.getByRole('toolbar', { name: 'Selection' })
  await expect(menu.getByRole('button', { name: 'Note', exact: true })).toBeVisible()
  await expect(menu.getByRole('button', { name: 'Define' })).toHaveCount(0)
})

test('a picture in the book opens on its own, and zooms', async ({ page }) => {
  const frame = await openReader(page)
  await frame.evaluate(() => {
    const c = document.createElement('canvas')
    c.width = c.height = 300
    const g = c.getContext('2d')!
    g.fillStyle = '#c63'
    g.fillRect(0, 0, 300, 300)
    const img = document.createElement('img')
    img.src = c.toDataURL()
    img.alt = 'A map'
    img.style.cssText = 'position:fixed;left:30%;top:20%;width:240px;height:240px'
    document.body.append(img)
    img.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))
  })
  const viewer = page.getByRole('dialog', { name: 'A map' })
  await expect(viewer).toBeVisible()
  await expect(viewer.getByText('100%')).toBeVisible()
  await viewer.getByRole('button', { name: 'Zoom in' }).click()
  await expect(viewer.getByText('140%')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(viewer).toHaveCount(0)
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible() // Esc closed only the picture
})

test('a book can have its own settings, and the others keep theirs', async ({ page }) => {
  await openReader(page)
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  const size = reader.locator('.size-value strong')
  await reader.getByRole('button', { name: 'Reading settings' }).click()
  await expect(size).toHaveText('100%')
  await reader.getByRole('switch', { name: /^Only for this book/ }).click()
  await reader.getByRole('button', { name: 'Larger text' }).click()
  await expect(size).toHaveText('110%')
  // Another book still has the shared size.
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await page.locator('.cell .card').nth(1).dblclick()
  await reader.getByRole('button', { name: 'Reading settings' }).click()
  await expect(size).toHaveText('100%')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  // The first one kept its own, and can go back to the shared ones.
  await page.locator('.cell .card').first().dblclick()
  await reader.getByRole('button', { name: 'Reading settings' }).click()
  await expect(size).toHaveText('110%')
  await reader.getByRole('switch', { name: /^Only for this book/ }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Use them' }).click()
  await expect(size).toHaveText('100%')
})

test('pages can turn by themselves, at the speed chosen', async ({ page }) => {
  await openReader(page)
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  const where = reader.getByText(/Page \d+ of \d+/)
  const first = await where.textContent()
  await reader.getByRole('button', { name: 'Read by itself' }).click()
  const bar = reader.getByRole('group', { name: 'Reading by itself' })
  await expect(bar).toContainText('Every 20 s')
  for (let i = 0; i < 3; i++) await bar.getByRole('button', { name: 'Faster' }).click()
  await expect(bar).toContainText('Every 5 s')
  await expect(where).not.toHaveText(first!, { timeout: 8000 })
  await bar.getByRole('button', { name: 'Stop reading by itself' }).click()
  await expect(bar).toHaveCount(0)
})

test('a book that scrolls moves down by itself', async ({ page }) => {
  const frame = await openReader(page)
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await reader.getByRole('button', { name: 'Reading settings' }).click()
  await reader.getByRole('tab', { name: 'Page' }).click()
  await reader.getByRole('group', { name: 'Layout' }).getByRole('button', { name: 'Scroll' }).click()
  await page.keyboard.press('Escape')
  // The page moves, not the text inside it.
  const top = () => frame.evaluate(() => window.frameElement!.getBoundingClientRect().top)
  await page.waitForTimeout(500)
  const before = await top()
  await reader.getByRole('button', { name: 'Read by itself' }).click()
  await expect(reader.getByRole('group', { name: 'Reading by itself' })).toContainText('Speed 4')
  await expect.poll(top, { timeout: 5000 }).toBeLessThan(before - 20)
})

test('the reading guide follows the line, by pointer or keyboard', async ({ page }) => {
  const frame = await openReader(page)
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await reader.getByRole('button', { name: 'Reading settings' }).click()
  await reader.getByRole('tab', { name: 'Light' }).click()
  await reader.getByRole('switch', { name: /^Reading guide/ }).click()
  await page.keyboard.press('Escape')
  await frame.locator('p').first().hover()
  const band = reader.locator('.guide')
  await expect(band).toBeVisible()
  const at = async () => (await band.boundingBox())!.y
  const before = await at()
  // The band sits on whole lines: the text of the line is inside it.
  const onLine = async () => {
    const b = (await band.boundingBox())!
    return frame.evaluate(({ y, h }) => {
      const f = window.frameElement!.getBoundingClientRect()
      const el = document.elementFromPoint(document.body.clientWidth / 4, y + h / 2 - f.top)
      const r = el?.getBoundingClientRect()
      return !!r && r.top + f.top <= y + 4
    }, { y: b.y, h: b.height })
  }
  expect(await onLine()).toBe(true)
  await page.keyboard.press('ArrowDown')
  await expect.poll(at).toBeGreaterThan(before + 10)
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowUp')
  const back = await at()
  await page.keyboard.press('ArrowUp')
  await expect.poll(at).toBeLessThan(back)
  if (process.env.SHOTS) await page.screenshot({ path: '/tmp/claude-1000/s/067543957869/scratchpad/guide.png' })
})

test('each turn is one screen, forward and back, and the count says so', async ({ page }) => {
  await openReader(page)
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  const counter = reader.getByText(/Page \d+ of \d+ in this chapter/)
  const read = async () => {
    const [, at, of] = (await counter.textContent())!.match(/Page (\d+) of (\d+)/)!.map(Number)
    const where = await page.evaluate(() => (document.querySelector('foliate-view') as any).renderer.getContents()[0].index)
    return { at, of, where }
  }
  // The screens of every chapter, in order, as they are turned.
  await expect(counter).toBeVisible()
  await page.waitForTimeout(300)
  const seen = [await read()]
  const sections = await page.evaluate(() => (document.querySelector('foliate-view') as any).book.sections.length)
  for (let n = 0; n < 60; n++) {
    const first = seen.at(-1)!
    if (first.where === sections - 1 && first.at === first.of) break // the end
    await page.keyboard.press('ArrowRight')
    const last = first
    await expect.poll(async () => JSON.stringify(await read())).not.toBe(JSON.stringify(last))
    const now = await read()
    if (now.where === last.where) expect(now.at).toBe(last.at + 1)
    else expect([now.where, now.at]).toEqual([last.where + 1, 1])
    seen.push(now)
  }
  expect(new Set(seen.map((x) => x.where)).size).toBe(sections) // every chapter went by
  // Quick presses are not lost: three at once go three screens.
  for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowLeft')
  await expect.poll(async () => JSON.stringify(await read())).toBe(JSON.stringify(seen.at(-4)))
  seen.splice(-3)
  // And back again, screen by screen.
  for (let i = seen.length - 2; i >= Math.max(0, seen.length - 12); i--) {
    await page.keyboard.press('ArrowLeft')
    await expect.poll(async () => JSON.stringify(await read())).toBe(JSON.stringify(seen[i]))
  }
})
