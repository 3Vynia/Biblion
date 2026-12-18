import type { Locator, Page } from '@playwright/test'

/** Panels that are a part of another entry of the index. */
const PARTS: Record<string, string> = { Ambience: 'Appearance', Backup: 'Library', 'Read aloud': 'Reading', Dictionaries: 'Reading' }

/** Opens Settings on one of its panels. */
export async function openPanel(page: Page, name: string) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  const parent = PARTS[name]
  await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: parent ?? name, exact: true }).click()
  if (parent) await page.getByRole('navigation', { name: parent, exact: true }).getByRole('button', { name, exact: true }).click()
}

/** Picks one entry of one of Biblion's own drop-down lists. */
export async function choose(combobox: Locator, option: string | RegExp) {
  await combobox.click()
  await combobox.page().getByRole('listbox').getByRole('option', { name: option, exact: typeof option === 'string' }).click()
}
