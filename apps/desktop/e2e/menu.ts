import type { Page } from '@playwright/test'

/** Opens an entry of the menu and, inside a group, one of its sections. */
export async function visit(page: Page, entry: string, section?: string) {
  const menu = page.getByRole('navigation', { name: 'Sections', exact: true })
  const group = menu.getByRole('group', { name: entry, exact: true })
  const button = menu.getByRole('button', { name: new RegExp(`^${entry}`) }).first()
  if (!section || (await button.getAttribute('aria-expanded')) !== 'true') await button.click()
  if (section) await group.getByRole('button', { name: new RegExp(`^${section}`) }).click()
}
