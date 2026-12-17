import type { Locator, Page } from '@playwright/test'

/** Opens Settings on one of its panels. */
export async function openPanel(page: Page, name: string) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name, exact: true }).click()
}

/** Picks one entry of one of Biblion's own drop-down lists. */
export async function choose(combobox: Locator, option: string | RegExp) {
  await combobox.click()
  await combobox.page().getByRole('listbox').getByRole('option', { name: option, exact: typeof option === 'string' }).click()
}
