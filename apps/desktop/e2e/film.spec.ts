// Pictures of the app for the video, sharper than the README's.
// Run with: FILM=1 pnpm exec playwright test e2e/film.spec.ts
import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'
import { openPanel } from './settings'

const OUT = '../../target/film/shots'

test.skip(!process.env.FILM, 'only when making the video')
test.use({
  viewport: { width: 1440, height: 900 },
  deviceScaleFactor: 1.5,
  launchOptions: { args: ['--autoplay-policy=no-user-gesture-required'] },
})

async function open(page: Page, theme: 'light' | 'dark', query = '') {
  await page.goto(`/dev/mock.html?showcase${query}`)
  await page.getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('radio', { name: theme === 'dark' ? 'Dark' : 'Light' }).click()
}
const shot = async (page: Page, name: string, wait = 1600) => {
  await page.mouse.move(1430, 890)
  await page.waitForTimeout(wait)
  await page.screenshot({ path: `${OUT}/${name}.png` })
}
const book = (page: Page, title: string) =>
  page.locator('.cell').filter({ has: page.getByText(title, { exact: true }) }).locator('.card').first()

test('home', async ({ page }) => {
  await open(page, 'dark')
  await page.getByRole('button', { name: 'Home' }).click()
  await shot(page, 'home')
})

test('library', async ({ page }) => {
  await open(page, 'dark')
  await visit(page, 'Library', 'Books')
  await shot(page, 'library')
  await book(page, 'Dune').click()
  await expect(page.getByRole('complementary', { name: 'Book details' })).toBeVisible()
  await shot(page, 'library-dune')
})

test('reader', async ({ page }) => {
  await open(page, 'light', '&voices')
  await visit(page, 'Library', 'Books')
  await book(page, 'Frankenstein').dblclick()
  await expect(page.getByRole('dialog', { name: /^Reading/ })).toBeVisible()
  await page.waitForTimeout(2500)
  await page.keyboard.press('a')
  await page.getByRole('radio', { name: /Sepia/ }).or(page.getByRole('button', { name: /Sepia/ })).first().click({ timeout: 3000 }).catch(() => {})
  await page.keyboard.press('Escape')
  await shot(page, 'reader')
  await page.getByRole('button', { name: 'Read aloud' }).click()
  await shot(page, 'reader-aloud', 2600)
})

test('audiobook', async ({ page }) => {
  await open(page, 'dark', '&audio')
  await visit(page, 'Library', 'Audiobooks')
  await page.locator('.cell .card').first().dblclick()
  await shot(page, 'audiobook', 2500)
})

test('ambience', async ({ page }) => {
  await open(page, 'dark')
  await openPanel(page, 'Ambience')
  await page.waitForTimeout(1200)
  await openPanel(page, 'Ambience')
  await page.locator('#ambience').getByRole('button', { name: 'Rainy library' }).click()
  await shot(page, 'ambience', 2500)
})

test('free', async ({ page }) => {
  await open(page, 'dark')
  await visit(page, 'Discover', 'Free books')
  await page.getByRole('button', { name: 'Turn on Project Gutenberg' }).click()
  await expect(page.locator('.book').first()).toBeVisible()
  await shot(page, 'free')
})

test('stats', async ({ page }) => {
  await open(page, 'dark')
  await visit(page, 'My reading', 'Stats')
  await shot(page, 'stats', 2200)
})

// The sound of the video: the real ambience, Rainy library, with the
// recorded instruments, taken from the page while it plays.
test.describe('sound', () => {
  test('rainy library', async ({ page }) => {
    test.setTimeout(150_000)
    const seconds = Number(process.env.FILM_SECONDS ?? 64)
    await page.route('**/film/instrument/*', (r) =>
      r.fulfill({ path: `../../target/film/instruments/${r.request().url().split('/').pop()}.pcm`, contentType: 'application/octet-stream' }),
    )
    await page.addInitScript(() => {
      const Original = window.AudioContext
      window.AudioContext = class extends Original {
        constructor(o?: AudioContextOptions) {
          super(o)
          ;(window as unknown as { __tap: MediaStreamAudioDestinationNode }).__tap = this.createMediaStreamDestination()
        }
      } as typeof AudioContext
      const connect = AudioNode.prototype.connect as (...a: unknown[]) => unknown
      AudioNode.prototype.connect = function (this: AudioNode, to: unknown, ...rest: unknown[]) {
        const tap = (window as unknown as { __tap?: MediaStreamAudioDestinationNode }).__tap
        if (to instanceof AudioDestinationNode && tap && tap.context === this.context) connect.call(this, tap)
        return connect.call(this, to, ...rest)
      } as typeof AudioNode.prototype.connect
    })
    await open(page, 'dark')
    await page.evaluate(() => {
      const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: { name?: string }, o: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__
      const invoke = internals.invoke
      internals.invoke = async (cmd, args, o) =>
        cmd === 'instrument' ? (await fetch(`/film/instrument/${args.name}`)).arrayBuffer() : invoke(cmd, args, o)
    })
    await openPanel(page, 'Ambience')
    await page.waitForTimeout(1200)
    await openPanel(page, 'Ambience')
    await page.locator('#ambience').getByRole('button', { name: 'Rainy library' }).click()
    await page.waitForFunction(() => (window as unknown as { __tap?: unknown }).__tap)
    const sound = await page.evaluate(async (seconds) => {
      const tap = (window as unknown as { __tap: MediaStreamAudioDestinationNode }).__tap
      const rec = new MediaRecorder(tap.stream, { mimeType: 'audio/webm;codecs=opus', audioBitsPerSecond: 256_000 })
      const parts: Blob[] = []
      rec.ondataavailable = (e) => parts.push(e.data)
      const done = new Promise((r) => (rec.onstop = r))
      rec.start(1000)
      await new Promise((r) => setTimeout(r, seconds * 1000))
      rec.stop()
      await done
      const bytes = new Uint8Array(await new Blob(parts).arrayBuffer())
      let s = ''
      for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
      return btoa(s)
    }, seconds)
    const { writeFileSync } = await import('node:fs')
    writeFileSync('../../target/film/sound.webm', Buffer.from(sound, 'base64'))
  })
})
