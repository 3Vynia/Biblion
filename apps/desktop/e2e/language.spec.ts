import { expect, test } from '@playwright/test'
import { choose } from './settings'

test('the language changes at once and back', async ({ page }) => {
  await page.goto('/dev/mock.html')
  await page.getByRole('button', { name: /^Settings/ }).click()
  await choose(page.getByRole('combobox', { name: 'Language' }), 'Español')
  await expect(page.getByRole('heading', { name: 'Ajustes' })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'es')
  await page.getByRole('button', { name: 'Biblioteca' }).first().click()
  await expect(page.getByRole('heading', { name: 'Libros', exact: true })).toBeVisible()

  await page.getByRole('button', { name: /^Ajustes/ }).click()
  await choose(page.getByRole('combobox', { name: 'Idioma' }), 'English')
  await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible()
})

test.describe('on a system in Spanish', () => {
  test.use({ locale: 'es-CO' })
  test('Biblion starts in Spanish', async ({ page }) => {
    await page.goto('/dev/mock.html')
    await expect(page.getByRole('button', { name: /^Inicio/ })).toBeVisible()
  })
})
