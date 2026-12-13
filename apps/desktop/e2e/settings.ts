import type { Page } from '@playwright/test'

/** Opens Settings on one of its panels. */
export async function openPanel(page: Page, name: string) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name, exact: true }).click()
}
