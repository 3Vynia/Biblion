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
  await page.getByRole('button', { name: 'See', exact: true }).click()
  await expect(card(page)).toContainText('Biblion 0.3.1 is out')
})
