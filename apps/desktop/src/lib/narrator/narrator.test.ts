import { describe, expect, it } from 'vitest'
import { DEFAULT_VOICE, normalizeVoice, voiceLanguage } from './settings'
import { piecesOf, quickStart, sentencesOf } from './text'

const cut = (text: string, places: [number, number][]) => places.map(([a, b]) => text.slice(a, b))
const sentences = (text: string, lang = 'es') => cut(text, sentencesOf(text, lang))

describe('sentences', () => {
  it('end where they should', () => {
    expect(sentences(' Nadie contestó. La lluvia caía.  ¿Y ella? ')).toEqual(['Nadie contestó.', 'La lluvia caía.', '¿Y ella?'])
  })

  it('go on after an abbreviation or a remark', () => {
    expect(sentences('El Sr. Pérez vino. La Dra. Ruiz no.')).toEqual(['El Sr. Pérez vino.', 'La Dra. Ruiz no.'])
    expect(sentences('—¡Hola! —dijo ella. —Adiós.')).toEqual(['—¡Hola! —dijo ella.', '—Adiós.'])
    expect(sentences('J. R. R. Tolkien wrote it. Mr. Smith read it.', 'en')).toEqual(['J. R. R. Tolkien wrote it.', 'Mr. Smith read it.'])
  })

  it('need something to say', () => {
    expect(sentences('* * *')).toEqual([])
    expect(sentences('')).toEqual([])
  })
})

describe('pieces', () => {
  const long = 'En un lugar de la Mancha, de cuyo nombre no quiero acordarme, no ha mucho tiempo que vivía un hidalgo de los de lanza en astillero, adarga antigua, rocín flaco y galgo corredor.'

  it('are cut where one breathes and lose nothing', () => {
    expect(piecesOf('Corta.')).toEqual([[0, 6]])
    const pieces = cut(long, piecesOf(long, 100))
    expect(pieces.every((p) => p.length <= 100)).toBe(true)
    expect(pieces[0].endsWith(',')).toBe(true)
    expect(pieces.join(' ')).toBe(long)
    // Without commas, between words; without spaces, anywhere.
    expect(cut('uno dos tres cuatro', piecesOf('uno dos tres cuatro', 10))).toEqual(['uno dos', 'tres', 'cuatro'])
    expect(piecesOf('x'.repeat(25), 10)).toEqual([[0, 10], [10, 20], [20, 25]])
  })

  it('start short to be heard soon', () => {
    const pieces = cut(long, quickStart(long, piecesOf(long)))
    expect(pieces.slice(0, 2)).toEqual(['En un lugar de la Mancha,', 'de cuyo nombre no quiero acordarme,'])
    expect(pieces.join(' ')).toBe(long)
    expect(quickStart('Corta.', [[0, 6]])).toEqual([[0, 6]])
    expect(quickStart('', [])).toEqual([])
  })
})

describe('voice settings', () => {
  it('survive anything stored', () => {
    expect(normalizeVoice(null)).toEqual(DEFAULT_VOICE)
    expect(normalizeVoice({ style: 'x', voices: { natural: 99, mystery: 9 }, speed: 9, pause: -1, quality: 'best', languages: { 1: 'es', 2: 'tlh' } })).toEqual({
      ...DEFAULT_VOICE,
      voices: { natural: 0, mystery: 9 },
      speed: 1.8,
      pause: 0,
      languages: { 1: 'es' },
    })
  })

  it('understand the language of a book', () => {
    expect(['es-MX', 'spa', 'EN', 'pt_BR', 'tlh', '', undefined].map(voiceLanguage)).toEqual(['es', 'es', 'en', 'pt', null, null, null])
  })
})
