import { expect, test, type Page } from '@playwright/test'
import { visit } from './menu'

const saved = (page: Page) =>
  page.evaluate(() => {
    const calls = (window as unknown as { __calls: { cmd: string; args: { value: Record<string, unknown> } }[] }).__calls
    return calls.filter((c) => c.cmd === 'set_ambience_settings').at(-1)?.args.value
  })

async function openAmbience(page: Page) {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('button', { name: 'Ambience', exact: true }).click()
  return page.locator('#ambience')
}

const tab = (page: Page, name: string) => page.locator('#ambience').getByRole('tab', { name, exact: true }).click()

test('a scene starts playing and shows up in the sidebar', async ({ page }) => {
  const panel = await openAmbience(page)
  await panel.getByRole('button', { name: 'Rainy library' }).click()
  await expect(panel.getByRole('button', { name: 'Rainy library' })).toHaveAttribute('aria-pressed', 'true')
  await tab(page, 'Sounds')
  await expect(panel.getByRole('switch', { name: 'Rain', exact: true })).toHaveAttribute('aria-checked', 'true')

  // Picking a scene starts it.
  const mini = page.locator('.sidebar')
  await expect(mini).toContainText('Rainy library')
  await mini.getByRole('button', { name: 'Pause ambience' }).click()
  await expect(panel.getByRole('button', { name: 'Play ambience' })).toBeVisible()
  await expect(mini.getByRole('button', { name: 'Pause ambience' })).toHaveCount(0)
})

test('modes, sliders and the sleep timer are saved', async ({ page }) => {
  const panel = await openAmbience(page)
  await tab(page, 'Music')
  await panel.getByRole('radio', { name: 'Focus' }).click()
  await expect(panel.getByRole('radio', { name: 'Focus' })).toHaveAttribute('aria-checked', 'true')
  await panel.getByRole('radio', { name: 'Harp' }).click()
  await expect(panel.getByRole('button', { name: 'Another piece' })).toBeVisible()
  await expect(panel.locator('.words')).toContainText('Harp, cello')
  await tab(page, 'Timer')
  await panel.getByRole('radio', { name: '30 min' }).click()
  await expect
    .poll(async () => {
      const v = (await saved(page)) as { timerMinutes: number; soundscape: { mode: string; ensemble: string; on: boolean } } | undefined
      return v && [v.soundscape.on, v.soundscape.mode, v.soundscape.ensemble, v.timerMinutes]
    })
    .toEqual([true, 'focus', 'harp', 30])

  await expect(panel.locator('.stage')).toContainText('30 min left')
  await tab(page, 'Music')
  await panel.getByRole('button', { name: 'Turn the music off' }).click()
  await expect(panel.getByRole('radio', { name: 'Focus' })).toHaveAttribute('aria-checked', 'false')
})

test('saving a mix and deleting it asks first', async ({ page }) => {
  const panel = await openAmbience(page)
  await tab(page, 'Sounds')
  await panel.getByRole('switch', { name: 'Fireplace' }).click()
  await panel.getByRole('slider', { name: 'Fireplace character' }).fill('0.8')
  await tab(page, 'Scenes')
  await panel.getByRole('button', { name: 'Save mix' }).click()
  await page.getByLabel('Scene name').fill('My corner')
  await page.getByRole('button', { name: 'Save scene' }).click()
  await expect(panel.getByRole('button', { name: 'My corner', exact: true })).toBeVisible()

  // Cancelling keeps the scene.
  await panel.getByRole('button', { name: 'Delete scene My corner' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel' }).click()
  await expect(panel.getByRole('button', { name: 'My corner', exact: true })).toBeVisible()

  await panel.getByRole('button', { name: 'Delete scene My corner' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Delete scene' }).click()
  await expect(panel.getByRole('button', { name: 'My corner', exact: true })).toHaveCount(0)
})

test('the reader has its own ambience panel', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await visit(page, 'Library', 'Books')
  await page.locator('.cell .card').first().dblclick()
  const reader = page.getByRole('dialog', { name: /^Reading/ })
  await expect(reader).toBeVisible()
  await reader.getByRole('button', { name: 'Ambience', exact: true }).click()
  await reader.getByRole('button', { name: 'Seaside' }).click()
  await expect(reader.getByRole('button', { name: 'Ambience', exact: true })).toHaveClass(/playing/)
})

test('your own music folder plays with the ambience', async ({ page }) => {
  const panel = await openAmbience(page)
  await tab(page, 'My songs')
  await page.evaluate(() => ((window as unknown as { __nextPath?: string }).__nextPath = '/home/me/Music'))
  await panel.getByRole('button', { name: /Choose a music folder/ }).click()
  const music = panel.getByRole('switch', { name: 'Play my music' })
  await expect(music).toBeChecked()
  await expect(panel.getByText('4 tracks')).toBeVisible()
  await expect(page.locator('.sidebar')).toContainText(/Pause ambience|ambience/i)

  // Next track, in folder order once shuffle is off.
  await panel.getByRole('button', { name: 'Shuffle' }).click()
  await expect(panel.getByRole('button', { name: 'Shuffle' })).toHaveAttribute('aria-pressed', 'false')
  const first = await panel.locator('.track-title').textContent()
  await panel.getByRole('button', { name: 'Next track' }).click()
  await expect(panel.locator('.track-title')).not.toHaveText(first!)
  await panel.getByRole('button', { name: 'Previous track' }).click()
  await expect(panel.locator('.track-title')).toHaveText(first!)

  // Forgetting the folder asks first.
  await panel.getByRole('button', { name: 'Stop using it' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel' }).click()
  await expect(music).toBeVisible()
  await panel.getByRole('button', { name: 'Stop using it' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Stop using it' }).click()
  await expect(panel.getByRole('button', { name: /Choose a music folder/ })).toBeVisible()
})

test('songs play from the files, can be moved along, and take turns with the instruments', async ({ page }) => {
  const panel = await openAmbience(page)
  await tab(page, 'My songs')
  await page.evaluate(() => ((window as unknown as { __nextPath?: string }).__nextPath = '/home/me/Music'))
  await panel.getByRole('button', { name: /Choose a music folder/ }).click()
  const bar = panel.locator('.bar')
  await expect(bar).toContainText('0:20')
  await panel.getByRole('slider', { name: 'Position in the song' }).fill('0.5')
  await expect(bar).toContainText('0:11', { timeout: 4000 })
  // When one ends, the next one begins by itself.
  const first = await panel.locator('.track-title').textContent()
  await panel.getByRole('slider', { name: 'Position in the song' }).fill('0.75')
  await expect(panel.locator('.track-title')).not.toHaveText(first!, { timeout: 6000 })

  // With turns, the instruments go first and the songs wait.
  await tab(page, 'Music')
  await panel.getByRole('radio', { name: 'Piano' }).click()
  await tab(page, 'My songs')
  await panel.getByRole('switch', { name: 'Take turns with the instruments' }).check({ force: true })
  await expect(panel.locator('.words')).toContainText('Piano, harp, cello')
})

test('a surprise is a mix that plays', async ({ page }) => {
  const panel = await openAmbience(page)
  await panel.getByRole('button', { name: 'Surprise me' }).click()
  await expect(panel.getByRole('button', { name: 'Pause ambience' })).toBeVisible()
  await tab(page, 'Sounds')
  expect(await panel.locator('.tile.on').count()).toBeGreaterThan(0)
})

test('the ambience is split into tabs, and arrow keys move between them', async ({ page }) => {
  const panel = await openAmbience(page)
  await expect(panel.getByRole('tab', { name: 'Scenes' })).toHaveAttribute('aria-selected', 'true')
  await expect(panel.getByRole('switch', { name: 'Fireplace' })).toHaveCount(0)
  await panel.getByRole('tab', { name: 'Scenes' }).focus()
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowRight')
  await expect(panel.getByRole('tab', { name: 'Sounds' })).toBeFocused()
  await expect(panel.getByRole('switch', { name: 'Fireplace' })).toBeVisible()
  // The stage stays above every tab.
  await expect(panel.getByRole('button', { name: 'Play ambience' })).toBeVisible()
  for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowLeft')
  await expect(panel.getByRole('tab', { name: 'Timer' })).toHaveAttribute('aria-selected', 'true')
})
