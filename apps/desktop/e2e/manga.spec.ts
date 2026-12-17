import { expect, test, type Page } from '@playwright/test'

type Call = { cmd: string; args: Record<string, unknown> }
const cmds = (page: Page) => page.evaluate(() => (window as unknown as { __calls: Call[] }).__calls.map((c) => c.cmd))

test('manga starts off; the engine is downloaded when asked, started and stopped', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: 'Manga', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Manga from Mihon’s extensions' })).toBeVisible()
  // Nothing goes online before it is turned on.
  expect((await cmds(page)).filter((c) => c === 'add_download' || c === 'start_manga_engine')).toEqual([])

  await page.getByRole('button', { name: 'Turn on manga' }).click()
  const plate = page.getByRole('region', { name: 'The manga engine' })
  await expect(plate).toContainText('Suwayomi v2.4.2373')
  await expect(plate).toContainText('Eclipse Temurin 25')
  await plate.getByRole('button', { name: /Download the engine/ }).click()

  // Downloaded and checked: it rests until started.
  await expect(plate.getByRole('status')).toContainText('Resting', { timeout: 10_000 })
  await plate.getByRole('button', { name: 'Start' }).click()
  await expect(plate.getByRole('status')).toContainText('Running')
  await plate.getByRole('button', { name: 'Stop' }).click()
  await expect(plate.getByRole('status')).toContainText('Resting')

  // Removing asks first.
  await plate.getByRole('button', { name: 'Remove engine' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove engine' }).click()
  await expect(plate.getByRole('button', { name: /Download the engine/ })).toBeVisible()
})
