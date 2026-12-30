import { expect, test, type Frame, type Page } from '@playwright/test'
import { visit } from './menu'
import { openPanel, choose } from './settings'

type Call = { cmd: string; args: { say?: { text: string; lang: string; voice: string; speed: number; steps: number } } }
const said = (page: Page) =>
  page.evaluate(() => (window as unknown as { __calls: Call[] }).__calls.filter((c) => c.cmd === 'voice_say').map((c) => c.args.say!))
const bar = (page: Page) => page.getByRole('region', { name: 'Reading aloud' })

async function openReader(page: Page, query = '?voices'): Promise<() => Frame> {
  await page.goto(`/dev/mock.html${query}`)
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().dblclick()
  const frame = () => page.frames().find((f) => f.url().startsWith('blob:'))!
  await expect.poll(async () => frame()?.locator('p').count().catch(() => 0)).toBeGreaterThan(0)
  await expect(page.getByRole('button', { name: 'Read aloud' })).toBeEnabled()
  return frame
}

/** What is marked in the book. */
const marked = (frame: Frame) =>
  frame.evaluate(() => {
    const h = (CSS as unknown as { highlights: Map<string, Set<Range>> }).highlights.get('biblion-voice')
    return h ? [...h].map(String).join('') : ''
  })

/** How many pieces of text the voice has marked at once. */
const markedCount = (frame: Frame) =>
  frame.evaluate(() => (CSS as unknown as { highlights: Map<string, Set<Range>> }).highlights.get('biblion-voice')?.size ?? 0)

test('the voices are downloaded when asked, and the download can wait', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Read aloud')
  const panel = page.locator('#voice')
  await expect(panel).toContainText('never sent anywhere')
  await expect(panel.locator('article')).toHaveCount(3)
  // Nothing goes online until it is allowed.
  await expect(panel.getByRole('button', { name: 'Download Supertonic 3' })).toHaveCount(0)
  await panel.getByRole('button', { name: 'Turn on downloads' }).click()
  await panel.getByRole('button', { name: 'Download Supertonic 3' }).click()
  await page.waitForTimeout(400)
  await panel.getByRole('button', { name: 'Pause' }).click()
  await expect(panel).toContainText('Paused')
  await panel.getByRole('button', { name: 'Go on' }).click()
  await expect(panel.getByRole('radiogroup', { name: 'Voice' })).toBeVisible()

  // Choosing a voice lets one hear it.
  await panel.getByRole('radio', { name: 'Voice 7, a man' }).click()
  await expect.poll(async () => (await said(page)).at(-1)?.voice).toBe('6')

  // Another model takes its place once it is here, and not before.
  await expect(panel.getByRole('button', { name: 'Use Kokoro' })).toHaveCount(0)
  await panel.getByRole('button', { name: 'Download Kokoro' }).click()
  await panel.getByRole('button', { name: 'Use Kokoro' }).click()
  await panel.getByRole('radio', { name: 'Voice Bella, a woman' }).click()
  await expect.poll(async () => (await said(page)).at(-1)?.voice).toBe('af_bella')

  // What was downloaded can be seen and removed in one place.
  await openPanel(page, 'Online services')
  const kept = page.locator('#privacy .thing').filter({ hasText: 'Voices,' })
  await expect(kept).toHaveCount(2)
  await page.getByRole('button', { name: 'Remove “Kokoro”' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove' }).click()
  await expect(kept).toHaveCount(1)
  await openPanel(page, 'Read aloud')

  await panel.getByRole('button', { name: 'Remove “Supertonic 3”' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove voices' }).click()
  await expect(panel.getByRole('button', { name: 'Download Supertonic 3' })).toBeVisible()

  await openPanel(page, 'Online services')
  const allowed = page.getByRole('switch', { name: 'Download voices' })
  await expect(allowed).toBeChecked()
  await page.getByText('Download voices', { exact: true }).click()
  await expect(allowed).not.toBeChecked()
  await openPanel(page, 'Read aloud')
  await expect(panel.getByRole('button', { name: 'Turn on downloads' })).toBeVisible()
})

test('a book without voices offers them', async ({ page }) => {
  await openReader(page, '')
  await page.keyboard.press('l')
  await expect(page.getByRole('complementary', { name: 'Read aloud' }).getByRole('button', { name: 'Turn on downloads' })).toBeVisible()
  await expect(bar(page)).toHaveCount(0)
})

test('the voice reads, marks the sentence and goes on', async ({ page }) => {
  const frame = await openReader(page)
  await page.getByRole('button', { name: 'Read aloud' }).click()
  await expect(bar(page)).toBeVisible()
  await expect.poll(() => marked(frame())).not.toBe('')
  const first = await marked(frame())
  await expect(bar(page).locator('.sentence')).toHaveText(first.replace(/\s+/g, ' ').trim())
  await expect.poll(() => marked(frame()), { timeout: 15_000 }).not.toBe(first)
  // Only the sentence being read is marked, never the ones before it.
  expect(await markedCount(frame())).toBe(1)

  // Neither the number of a note nor the hidden note are read.
  await expect.poll(async () => (await said(page)).map((s) => s.text)).toContain('The keeper kept a logbook on the windowsill.')
  expect((await said(page)).some((s) => s.text.includes('Its pages smelled'))).toBe(false)

  // Space pauses and nothing moves.
  await page.keyboard.press(' ')
  await expect(bar(page).getByRole('button', { name: 'Go on reading' })).toBeVisible()
  const here = await marked(frame())
  await page.waitForTimeout(700)
  expect(await marked(frame())).toBe(here)

  // By sentences, back and forth.
  await bar(page).getByRole('button', { name: 'Previous sentence' }).click()
  await expect.poll(() => marked(frame())).toBe(first)
  await page.keyboard.press('l')
  await expect(bar(page)).toHaveCount(0)
  expect(await marked(frame())).toBe('')
})

test('it goes on to the next chapter', async ({ page }) => {
  const frame = await openReader(page)
  await page.keyboard.press('l')
  await expect(bar(page)).toBeVisible()
  const chapter = frame().url()
  for (let i = 0; i < 60 && frame()?.url() === chapter; i++) {
    const next = bar(page).getByRole('button', { name: 'Next sentence' })
    if (await next.count()) await next.click()
    await page.waitForTimeout(60)
  }
  expect(frame().url()).not.toBe(chapter)
  await expect.poll(() => marked(frame())).not.toBe('')
})

test('it starts where the reader asks, in the language and style chosen', async ({ page }) => {
  const frame = await openReader(page)
  await frame().evaluate(() => {
    const p = document.querySelectorAll('p')[2]
    const range = document.createRange()
    range.setStart(p.firstChild!, 0)
    range.setEnd(p.firstChild!, 9)
    document.getSelection()!.removeAllRanges()
    document.getSelection()!.addRange(range)
    document.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }))
  })
  const start = await frame().evaluate(() => document.querySelectorAll('p')[2].textContent!.trim().slice(0, 9))
  await page.getByRole('toolbar', { name: 'Selection' }).getByRole('button', { name: 'Listen' }).click()
  await expect.poll(async () => (await said(page))[0]?.text.slice(0, 9)).toBe(start)

  await bar(page).getByRole('button', { name: 'Voice settings' }).click()
  const panel = page.getByRole('complementary', { name: 'Read aloud' })
  await panel.getByRole('button', { name: 'Mystery' }).click()
  await expect.poll(async () => (await said(page)).at(-1)?.voice).toBe('6')
  await choose(panel.getByRole('combobox', { name: 'Language of this book' }), 'French')
  await expect.poll(async () => (await said(page)).at(-1)?.lang).toBe('fr')
  await expect(bar(page)).toBeVisible()
})

test('the voice is set in tabs while reading: who speaks, how it sounds, and the models', async ({ page }) => {
  await openReader(page)
  await page.getByRole('button', { name: 'Read aloud', exact: true }).click()
  await expect(bar(page)).toBeVisible()
  await bar(page).getByRole('button', { name: 'Voice settings' }).click()
  const panel = page.getByRole('complementary', { name: 'Read aloud' })
  await panel.getByRole('tab', { name: 'Sound' }).click()
  await panel.getByRole('button', { name: 'Less: Volume' }).click()
  await panel.getByRole('button', { name: 'More: Speed' }).click()
  const saved = () =>
    page.evaluate(() => (window as unknown as { __calls: { cmd: string; args: { value: { voice: object } } }[] }).__calls.findLast((x) => x.cmd === 'set_ui_settings')?.args.value.voice)
  await expect.poll(saved).toMatchObject({ volume: 0.95, speed: 1.05 })
  // The speed is asked of the voice once the slider stops.
  await expect.poll(async () => (await said(page)).at(-1)?.speed).toBeCloseTo(1.05)
  await panel.getByRole('button', { name: 'Put back' }).click()
  await expect.poll(saved).toMatchObject({ volume: 1, speed: 1 })
  await panel.getByRole('tab', { name: 'Models' }).click()
  await expect(panel.locator('article').first()).toBeVisible()
})

test('the page can be left and found again', async ({ page }) => {
  const frame = await openReader(page)
  await page.keyboard.press('l')
  await expect.poll(() => marked(frame())).not.toBe('')
  await page.keyboard.press(' ')
  await page.waitForTimeout(800) // the pages are made again for the bar
  await page.keyboard.press('ArrowRight')
  await bar(page).getByRole('button', { name: 'Back to the voice' }).click()
  await expect(bar(page).locator('.sentence')).toBeVisible()

  // Or the voice comes to the page.
  const first = await marked(frame())
  await page.waitForTimeout(600) // the page is still going back
  await page.keyboard.press('ArrowRight')
  await bar(page).getByRole('button', { name: 'Read from this page' }).click()
  await expect.poll(() => marked(frame())).not.toBe(first)
  await expect(bar(page).locator('.sentence')).toBeVisible()
})

test('each book is read by a voice that speaks its language', async ({ page }) => {
  // Only Spanish is here, and the book is in English.
  await openReader(page, '?voices=pocket-es')
  await page.keyboard.press('l')
  const panel = page.getByRole('complementary', { name: 'Read aloud' })
  await expect(panel).toContainText('None of your voices speaks English')
  await panel.getByRole('button', { name: 'Turn on downloads' }).or(panel.getByText('To get more voices')).first().waitFor()

  // Kokoro was not chosen, but it can.
  await openReader(page, '?voices=kokoro,pocket-es')
  await page.keyboard.press('l')
  await expect(bar(page)).toBeVisible()
  await expect.poll(async () => (await said(page))[0]?.voice).toBe('af_heart')
})
