import { afterEach, describe, expect, it, vi } from 'vitest'
import { backendText } from './api'
import { bestLanguage, formatList, i18n, LANGUAGES, tr, trn } from './i18n.svelte'
// @ts-expect-error a plain script, also run by `pnpm run i18n`
import { catalogs, problems, textsInCode } from '../../scripts/i18n.mjs'

describe('languages', () => {
  afterEach(() => vi.unstubAllGlobals())

  const use = async (language: string) => {
    vi.stubGlobal('document', { documentElement: { lang: '' } })
    vi.stubGlobal('navigator', { languages: ['es-CO', 'en'] })
    await i18n.use(language)
  }

  it('picks the first language of the system that Biblion speaks', () => {
    expect(bestLanguage(['es-CO', 'en'])).toBe('es')
    expect(bestLanguage(['xx', 'en-GB'])).toBe('en')
    expect(bestLanguage([])).toBe('en')
  })

  it('translates, fills in values and picks plurals', async () => {
    await use('system')
    expect(i18n.language).toBe('es')
    expect(tr('Page {page} of {count}', { page: 3, count: 9 })).toBe('Página 3 de 9')
    expect(trn(1, '{n} book', '{n} books')).toBe('1 libro')
    expect(trn(2, '{n} book', '{n} books')).toBe('2 libros')
    expect(formatList(['a', 'b', 'c'])).toBe('a, b y c')
    expect(tr('Not a text of Biblion')).toBe('Not a text of Biblion')
  })

  it('shows English as written in the code, without its context', async () => {
    await use('en')
    expect(tr('Read||mood')).toBe('Read')
    expect(trn(1, '{n} book', '{n} books')).toBe('1 book')
    expect(trn(1500, '{n} book', '{n} books')).toBe('1,500 books')
  })

  it('translates messages of the backend that carry a path', async () => {
    await use('es')
    expect(backendText('/a/b is not a folder')).toBe('/a/b no es una carpeta')
    expect(backendText('Could not reach LibriVox: no route')).toBe('No se pudo conectar con LibriVox: no route')
    expect(backendText('something else')).toBe('something else')
  })

  it('has every text in every language, and nothing left over', () => {
    const texts = textsInCode()
    const found = catalogs() as [string, object][]
    expect(found.map(([code]) => code).sort()).toEqual(LANGUAGES.map((l) => l.code).filter((c) => c !== 'en').sort())
    for (const [code, catalog] of found) expect(problems(code, catalog, texts)).toEqual([])
  })
})
