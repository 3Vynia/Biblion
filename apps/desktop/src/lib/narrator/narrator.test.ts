import { describe, expect, it } from 'vitest'
import { speakerFor } from './catalog'
import { DEFAULT_VOICE, normalizeVoice, voiceLanguage, voiceOf } from './settings'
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
    expect(normalizeVoice({ engine: 'x', style: 'x', voices: { pocket: { natural: 'nobody', mystery: 'alba' } }, speed: 9, pause: -1, volume: 7, quality: 'best', languages: { 1: 'es', 2: 'tlh' } })).toEqual({
      ...DEFAULT_VOICE,
      voices: { ...DEFAULT_VOICE.voices, pocket: { natural: 'lola', mystery: 'alba' } },
      speed: 1.8,
      pause: 0,
      volume: 1.5,
      languages: { 1: 'es' },
    })
  })

  it('keep the voices chosen before there were more models', () => {
    expect(normalizeVoice({ voices: { natural: 3, mystery: 99 } }).voices.supertonic).toEqual({ natural: '3', mystery: '6' })
  })

  it('find who speaks a language', () => {
    const have = (...ids: string[]) => ids.map((id) => ({ id, installed: true, size: 1, done: 1 }))
    expect(speakerFor('es', 'pocket', have('kokoro', 'pocket-es'))?.pack).toBe('pocket-es')
    expect(speakerFor('en', 'pocket', have('kokoro', 'pocket-es'))?.pack).toBe('kokoro')
    expect(speakerFor('fr', 'pocket', have('kokoro', 'pocket-es'))).toBeNull()
    expect(voiceOf(DEFAULT_VOICE, 'kokoro', 'es')).toEqual({ voice: 'ef_dora', lang: 'es-419' })
    expect(voiceOf(DEFAULT_VOICE, 'kokoro', 'en')).toEqual({ voice: 'af_heart', lang: 'en' })
  })

  it('understand the language of a book', () => {
    expect(['es-MX', 'spa', 'EN', 'pt_BR', 'tlh', '', undefined].map(voiceLanguage)).toEqual(['es', 'es', 'en', 'pt', null, null, null])
  })
})
