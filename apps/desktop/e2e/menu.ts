import type { Page } from '@playwright/test'

/** Opens an entry of the menu and, inside a group, one of its tabs. */
export async function visit(page: Page, entry: string, tab?: string) {
  await page.getByRole('navigation', { name: 'Sections', exact: true }).getByRole('button', { name: new RegExp(`^${entry}`) }).click()
  if (tab) await page.getByRole('navigation', { name: entry, exact: true }).getByRole('button', { name: new RegExp(`^${tab}`) }).click()
}
