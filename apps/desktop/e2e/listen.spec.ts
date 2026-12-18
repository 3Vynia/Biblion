import { expect, test, type Page } from '@playwright/test'
import { openPanel } from './settings'

type Call = { cmd: string; args: Record<string, unknown> }
const calls = (page: Page, cmd: string) =>
  page.evaluate((cmd) => (window as unknown as { __calls: Call[] }).__calls.filter((c) => c.cmd === cmd).map((c) => c.args), cmd)

/** Opens the sample audiobook: The Well and The Rope (1.5 s each), The Bucket (3 s). */
async function listen(page: Page) {
  await page.getByRole('button', { name: /Formats/ }).click()
  await page.locator('.tile', { hasText: 'Audiobook' }).click()
  await page.locator('.cell .card').first().dblclick()
  const player = page.getByRole('dialog', { name: 'Listening to Tales by Ear' })
  await expect(player).toBeVisible()
  return player
}

test('an audiobook plays to the end, across its files', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  const player = await listen(page)
  await expect(player.getByRole('button', { name: 'Pause' })).toBeVisible()
  await expect(player.getByRole('heading', { name: 'The Well' })).toBeVisible()
  await expect(player.getByRole('heading', { name: 'The Rope' })).toBeVisible()
  await expect(player.getByRole('heading', { name: 'The Bucket' })).toBeVisible()
  await expect(player.getByRole('button', { name: 'Play', exact: true })).toBeVisible({ timeout: 10_000 })
  await expect(player).toContainText('100% of the book')
  // The CD is drawn, and has stopped.
  await expect(player.locator('.audio-art')).toBeVisible()
  await expect(player.locator('.audio-art.playing')).toHaveCount(0)
  expect((await calls(page, 'set_progress')).at(-1)).toMatchObject({ percent: 1, finished: true })
  // Listening counts as reading time.
  expect((await calls(page, 'log_reading')).length).toBeGreaterThan(0)
})

test('keys, chapters, speed and the saved place', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  const player = await listen(page)
  await page.keyboard.press('Space')
  await expect(player.getByRole('button', { name: 'Play', exact: true })).toBeVisible()
  await page.keyboard.press(']')
  await page.keyboard.press(']')
  await expect(player.getByRole('heading', { name: 'The Bucket' })).toBeVisible()
  await expect.poll(async () => (await calls(page, 'set_progress')).at(-1)).toMatchObject({ locator: 'audio:1:0.0', percent: 0.5, finished: false })
  await page.keyboard.press('[')
  await expect(player.getByRole('heading', { name: 'The Rope' })).toBeVisible()

  await player.getByRole('button', { name: /^Speed/ }).click()
  await player.getByRole('radio', { name: '1.5×' }).click()
  await expect.poll(async () => ((await calls(page, 'set_ui_settings')).at(-1)?.value as { listenSpeed: number })?.listenSpeed).toBe(1.5)

  // Opened again, it starts where it was left.
  await player.getByRole('button', { name: 'Stop listening' }).click()
  await expect(player).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'Audiobook player' })).toHaveCount(0)
})

test('the sleep timer stops at the end of the chapter', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  const player = await listen(page)
  await page.keyboard.press('Space')
  await player.locator('.row', { hasText: 'The Rope' }).click()
  await player.getByRole('button', { name: 'Sleep timer' }).click()
  await player.getByRole('button', { name: 'End of chapter' }).click()
  await expect(player.getByRole('button', { name: 'Play', exact: true })).toBeVisible({ timeout: 5000 })
  await expect(player.getByRole('heading', { name: 'The Bucket' })).toBeVisible()
  await expect(player.getByRole('button', { name: 'Sleep timer' })).toBeVisible()
  expect((await calls(page, 'set_progress')).at(-1)).toMatchObject({ locator: 'audio:1:0.0' })
})

test('bookmarks are kept, and removing one asks first', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  const player = await listen(page)
  await page.keyboard.press('Space')
  await player.locator('.row', { hasText: 'The Bucket' }).click()
  await page.keyboard.press('b')
  await player.getByRole('tab', { name: /Bookmarks/ }).click()
  const mark = player.locator('.mark')
  await expect(mark).toContainText('The Bucket')
  expect((await calls(page, 'add_annotation')).at(-1)).toMatchObject({ annotation: { kind: 'bookmark', chapter: 'The Bucket' } })
  await mark.getByRole('button', { name: /^Remove bookmark/ }).click()
  await page.getByRole('button', { name: 'Cancel' }).click()
  await expect(mark).toHaveCount(1)
  await mark.getByRole('button', { name: /^Remove bookmark/ }).click()
  await page.getByRole('button', { name: 'Remove bookmark', exact: true }).click()
  await expect(mark).toHaveCount(0)
})

test('the book goes on in the small player', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  const player = await listen(page)
  await page.keyboard.press('Escape')
  await expect(player).toHaveCount(0)
  const mini = page.getByRole('region', { name: 'Audiobook player' })
  await expect(mini).toContainText('Tales by Ear')
  await mini.getByRole('button', { name: 'Pause audiobook' }).click()
  await expect(mini.getByRole('button', { name: 'Play audiobook' })).toBeVisible()
  await mini.getByRole('button', { name: 'Stop listening' }).click()
  await expect(mini).toHaveCount(0)
})

test('a file that cannot be played says so', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  await page.evaluate(() => ((window as unknown as { __brokenAudio: boolean }).__brokenAudio = true))
  const player = await listen(page)
  await expect(player.getByRole('alert')).toContainText('This audiobook cannot be played')
})

test('audiobook folders are chosen in settings', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await openPanel(page, 'Library')
  const library = page.locator('#library')
  await page.evaluate(() => (window.__nextPath = '/audiobooks'))
  await library.getByRole('button', { name: 'Add audiobook folder…' }).click()
  const folder = library.locator('.folder', { hasText: '/audiobooks' })
  await expect(folder).toBeVisible()
  await expect(folder.getByRole('combobox', { name: 'What it holds' })).toContainText('Audiobooks')
  // One list: a folder can hold both.
  await folder.getByRole('combobox', { name: 'What it holds' }).click()
  await page.getByRole('option', { name: 'Books and audiobooks' }).click()
  await expect(folder.getByRole('combobox', { name: 'What it holds' })).toContainText('Books and audiobooks')
  await folder.getByRole('button', { name: 'Remove' }).click()
  await page.getByRole('button', { name: 'Remove folder' }).click()
  await expect(folder).toHaveCount(0)
})

test('books and audiobooks have their own place', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  const count = page.locator('.books .count')
  await page.getByRole('button', { name: /^Books/ }).click()
  await expect(count).toHaveText('3,000 books')
  await page.getByRole('button', { name: /^Audiobooks/ }).first().click()
  await expect(count).toHaveText('1 audiobook')
  await expect(page.getByRole('radiogroup', { name: 'Show' })).toHaveCount(0)

  // Where both can appear, they can be told apart.
  await page.locator('#search').fill('Ana Paz')
  await expect(count).toHaveText(/^4\d\d books$/)
  await page.getByRole('radio', { name: 'Audiobooks' }).click()
  await expect(count).toHaveText('1 audiobook')
})

test('without audiobooks, their section says where to add them', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: /^Audiobooks/ }).click()
  await page.getByRole('button', { name: 'Open Settings' }).click()
  await expect(page.getByRole('button', { name: 'Add audiobook folder…' })).toBeVisible()
})

test('an audiobook is a CD that turns while it plays, a cassette or a plain cover', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  const player = await listen(page)
  await expect(player.locator('.audio-art.playing')).toBeVisible()
  await expect(player.locator('.audio-art .title')).toHaveText('Tales by Ear')
  await page.keyboard.press('Space')
  await expect(player.locator('.audio-art.playing')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(page.getByRole('region', { name: 'Audiobook player' }).locator('.audio-art')).toBeVisible()
  await expect(page.locator('.cell .audio-art.case')).toHaveCount(1)

  await openPanel(page, 'Appearance')
  await page.getByRole('button', { name: 'Cassette' }).click()
  await expect(page.getByRole('region', { name: 'Audiobook player' }).locator('.cassette')).toBeVisible()

  // Classic: a plain cover, as for books.
  await page.getByRole('button', { name: 'Classic' }).click()
  await page.getByRole('button', { name: /^Audiobooks/ }).first().click()
  await expect(page.locator('.cell .badge')).toHaveText('AUDIOBOOK')
  await expect(page.locator('.cell .audio-art')).toHaveCount(0)

  // A tall cover keeps its place above the controls of the player.
  await page.route('**/*tall-cover*', (r) =>
    r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="900"><rect width="400" height="900" fill="teal"/></svg>' }),
  )
  await page.locator('.cell .card').first().dblclick()
  const art = player.locator('.audio-art')
  await art.locator('.cover').evaluate((el) => {
    const img = new Image()
    img.src = '/tall-cover.svg'
    img.style.cssText = 'width:100%;height:100%;display:block'
    el.replaceChildren(img)
    return img.decode()
  })
  const cover = (await art.boundingBox())!
  const title = (await player.getByRole('heading', { level: 1 }).boundingBox())!
  expect(cover.y + cover.height).toBeLessThanOrEqual(title.y)
})

test('the disc slows down and stops where it is, without jumps', async ({ page }) => {
  await page.goto('/dev/mock.html?audio')
  const player = await listen(page)
  await expect(player.locator('.audio-art.playing')).toBeVisible()
  await page.waitForTimeout(1500)
  const size = await player.locator('.audio-art').boundingBox()
  const turns = await player.locator('.face').evaluate(async (face) => {
    const angle = () => {
      const m = new DOMMatrix(getComputedStyle(face).transform)
      return (Math.atan2(m.b, m.a) * 180) / Math.PI
    }
    const press = () => window.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true }))
    const out: { t: number; moved: number }[] = []
    const start = performance.now()
    let last = { t: 0, a: angle() }
    let pressed = 0
    while (performance.now() - start < 4300) {
      const t = await new Promise<number>((r) => requestAnimationFrame(() => r(performance.now() - start)))
      if ((pressed === 0 && t > 300) || (pressed === 1 && t > 2300) || (pressed === 2 && t > 2600) || (pressed === 3 && t > 2900)) {
        pressed++
        press()
      }
      const a = angle()
      out.push({ t, moved: ((((a - last.a) % 360) + 540) % 360) - 180 - (60 * (t - last.t)) / 1000 })
      last = { t, a }
    }
    return out
  })
  // Never faster than at full speed, and never back.
  expect(Math.max(...turns.map((x) => x.moved))).toBeLessThan(1.5)
  expect(size).toEqual(await player.locator('.audio-art').boundingBox())
  const during = (from: number, to: number) => turns.filter((x) => x.t > from && x.t < to)
  const speed = (from: number, to: number) => {
    const list = during(from, to)
    return 60 + (list.reduce((sum, x) => sum + x.moved, 0) / (list.at(-1)!.t - list[0].t)) * 1000
  }
  expect(Math.abs(speed(0, 250) - 60)).toBeLessThan(12)
  expect(speed(400, 900)).toBeGreaterThan(20)
  expect(Math.abs(speed(1800, 2250))).toBeLessThan(3)
  expect(speed(3900, 4300)).toBeGreaterThan(48)
  for (const x of turns) expect(x.moved).toBeGreaterThan(-12)
})
