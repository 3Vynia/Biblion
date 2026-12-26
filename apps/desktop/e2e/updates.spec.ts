import { expect, test } from '@playwright/test'
import { openPanel } from './settings'

test.beforeEach(async ({ page }) => {
  await page.goto('/dev/mock.html')
})

const card = (page: import('@playwright/test').Page) => page.getByRole('region', { name: 'Updates' })

test('nothing is asked at start until the user turns it on', async ({ page }) => {
  await page.waitForTimeout(500)
  expect(await page.evaluate(() => window.__calls.filter((c) => c.cmd === 'update_check').length)).toBe(0)
  await openPanel(page, 'About')
  await expect(card(page).getByRole('switch', { name: /Look for new versions/ }).or(card(page).getByRole('checkbox', { name: /Look for new versions/ }))).not.toBeChecked()
})

test('the newest version says so', async ({ page }) => {
  await openPanel(page, 'About')
  await card(page).getByRole('button', { name: 'Look for updates' }).click()
  await expect(card(page)).toContainText('You have the newest version')
})

test('a new version is installed after asking, then Biblion opens again', async ({ page }) => {
  await page.evaluate(() => (window.__update = '0.3.1'))
  await openPanel(page, 'About')
  await card(page).getByRole('button', { name: 'Look for updates' }).click()
  await expect(card(page)).toContainText('Biblion 0.3.1 is out')
  await card(page).getByRole('button', { name: 'Update now' }).click()
  const ask = page.getByRole('alertdialog')
  await expect(ask).toContainText('a backup is made first')
  await ask.getByRole('button', { name: 'Cancel' }).click()
  expect(await page.evaluate(() => window.__calls.some((c) => c.cmd === 'update_install'))).toBe(false)

  await card(page).getByRole('button', { name: 'Update now' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Update', exact: true }).click()
  await expect(card(page)).toContainText('The new version is installed')
  await card(page).getByRole('button', { name: 'Open again now' }).click()
  expect(await page.evaluate(() => window.__calls.some((c) => c.cmd === 'update_restart'))).toBe(true)
})

test('without a connection it says what to do', async ({ page }) => {
  await page.evaluate(() => (window.__update = 'offline'))
  await openPanel(page, 'About')
  await card(page).getByRole('button', { name: 'Look for updates' }).click()
  await expect(card(page)).toContainText('Check the connection')
  await expect(card(page).getByRole('button', { name: 'Try again' })).toBeVisible()
})

test('the switch is kept', async ({ page }) => {
  await openPanel(page, 'About')
  await card(page).getByText('Look for new versions when Biblion opens').click()
  expect(await page.evaluate(() => window.__calls.find((c) => c.cmd === 'set_check_updates')?.args)).toEqual({ on: true })
})

test('when turned on, a new version is told at start', async ({ page }) => {
  await page.clock.install()
  await page.goto('/dev/mock.html?update=0.3.1')
  await expect(page.locator('.sidebar')).toBeVisible()
  await page.waitForFunction(() => window.__calls.some((c) => c.cmd === 'get_check_updates'))
  await page.clock.runFor(14_000)
  expect(await page.evaluate(() => window.__calls.some((c) => c.cmd === 'update_check'))).toBe(false)
  await page.clock.runFor(2_000)
  await expect(page.getByText('Biblion 0.3.1 is ready to download')).toBeVisible()
  await page.getByRole('button', { name: 'What’s new', exact: true }).click()
  await expect(card(page)).toContainText('Biblion 0.3.1 is out')
})

test('a new version says what it brings before it is installed, and the menu reminds of it', async ({ page }) => {
  await page.evaluate(() => (window.__update = '0.3.1'))
  await openPanel(page, 'About')
  await card(page).getByRole('button', { name: 'Look for updates' }).click()
  const brings = card(page).getByRole('region', { name: 'What Biblion 0.3.1 brings' })
  await expect(brings).toContainText('Pages that count true')
  await expect(brings).toContainText('Quick presses are not lost')
  await expect(brings).not.toContainText('Already here') // that one is installed
  await expect(brings).not.toContainText('Not out yet')
  expect(await page.evaluate(() => window.__calls.find((c) => c.cmd === 'update_check')?.args)).toEqual({ lang: expect.stringMatching(/^en/) })
  await expect(page.locator('.sidebar')).toContainText('New version')
  await expect(card(page).getByRole('button', { name: 'Update now' })).toBeVisible()
})

test('after an update, what is new is shown once', async ({ page }) => {
  await page.goto('/dev/mock.html?updated')
  const news = page.getByRole('dialog', { name: /^Biblion .* is here/ })
  await expect(news).toBeVisible()
  await expect(news.locator('h6').first()).toBeVisible()
  await news.getByRole('button', { name: 'Start reading' }).click()
  await expect(news).toBeHidden()
  await expect
    .poll(() => page.evaluate(() => (window.__calls.filter((c) => c.cmd === 'set_ui_settings').at(-1)?.args as { value?: { seenVersion?: string } })?.value?.seenVersion))
    .toMatch(/^\d/)
})

test('a first start shows no news', async ({ page }) => {
  await page.waitForTimeout(800)
  await expect(page.getByRole('dialog', { name: /is here/ })).toHaveCount(0)
})
