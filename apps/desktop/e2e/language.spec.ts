import { expect, test } from '@playwright/test'

test('the language changes at once and back', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: /^Settings/ }).click()
  await page.getByRole('combobox', { name: 'Language' }).selectOption('es')
  await expect(page.getByRole('heading', { name: 'Ajustes' })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'es')
  await page.getByRole('button', { name: /^Libros [\d.]/ }).click()
  await expect(page.getByRole('heading', { name: 'Libros', exact: true })).toBeVisible()

  await page.getByRole('button', { name: /^Ajustes/ }).click()
  await page.getByRole('combobox', { name: 'Idioma' }).selectOption('en')
  await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible()
})

test.describe('on a system in Spanish', () => {
  test.use({ locale: 'es-CO' })
  test('Biblion starts in Spanish', async ({ page }) => {
    await page.goto('/dev/mock.html')
    await expect(page.getByRole('button', { name: /^Inicio/ })).toBeVisible()
  })
})
