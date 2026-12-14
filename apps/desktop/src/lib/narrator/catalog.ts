// The models that can read aloud, with what each one needs and the voices it
// has. The figures were measured on a modest laptop of 2022 (two threads of a
// Ryzen 5 7520U), and the clarity with a speech recogniser listening to them.

import { msg } from '../i18n.svelte'
import type { VoiceStatus } from '../types'

export type EngineId = 'supertonic' | 'kokoro' | 'pocket'

export interface VoiceInfo {
  id: string
  name: string
  woman: boolean
}

export interface Engine {
  id: EngineId
  name: string
  by: string
  what: string
  rate: number
  /** 1 to 5: how well its words are understood, how fast it makes them, and how little it asks of the computer. */
  clarity: number
  speed: number
  light: number
  /** Seconds of voice made in each second, and megabytes while it speaks. */
  times: number
  memory: number
  /** Chooses between quick and good. */
  quality: boolean
  /** What is downloaded, and the languages that come with each. */
  packs: { id: string; langs: readonly string[] }[]
  licence: { name: string; url: string }
}

const SUPERTONIC_LANGUAGES = [
  'ar', 'bg', 'cs', 'da', 'de', 'el', 'en', 'es', 'et', 'fi', 'fr', 'hi', 'hr', 'hu', 'id', 'it',
  'ja', 'ko', 'lt', 'lv', 'nl', 'pl', 'pt', 'ro', 'ru', 'sk', 'sl', 'sv', 'tr', 'uk', 'vi',
] as const

export const ENGINES: Engine[] = [
  {
    id: 'supertonic',
    name: 'Supertonic 3',
    by: 'Supertone',
    what: msg('The all-rounder: quick, clear, and it speaks almost any language.'),
    rate: 44_100,
    clarity: 5,
    speed: 5,
    light: 4,
    times: 2.5,
    memory: 310,
    quality: true,
    packs: [{ id: 'supertonic-3', langs: SUPERTONIC_LANGUAGES }],
    licence: { name: 'OpenRAIL-M', url: 'https://huggingface.co/Supertone/supertonic-3/blob/main/LICENSE' },
  },
  {
    id: 'kokoro',
    name: 'Kokoro',
    by: 'hexgrad',
    what: msg('A careful storyteller, at its best in English. The smallest download.'),
    rate: 24_000,
    clarity: 5,
    speed: 3,
    light: 4,
    times: 1.6,
    memory: 350,
    quality: false,
    packs: [{ id: 'kokoro', langs: ['es', 'en'] }],
    licence: { name: 'Apache 2.0', url: 'https://huggingface.co/hexgrad/Kokoro-82M' },
  },
  {
    id: 'pocket',
    name: 'Pocket TTS',
    by: 'Kyutai',
    what: msg('Close to a person talking, with more character and some slips. It asks for more memory, and each language is downloaded apart.'),
    rate: 24_000,
    clarity: 3,
    speed: 3,
    light: 2,
    times: 1.9,
    memory: 720,
    quality: false,
    packs: ['es', 'en', 'de', 'it', 'pt'].map((l) => ({ id: `pocket-${l}`, langs: [l] })),
    licence: { name: 'CC BY 4.0', url: 'https://huggingface.co/kyutai/pocket-tts' },
  },
]

export const engineOf = (id: EngineId) => ENGINES.find((e) => e.id === id)!
export const engineOfPack = (pack: string) => ENGINES.find((e) => e.packs.some((p) => p.id === pack))

const people = (women: string, men: string): VoiceInfo[] =>
  [women, men].flatMap((list, man) => list.split(' ').map((pair) => ({ id: pair.split(':')[0], name: pair.split(':')[1], woman: !man })))

const VOICES: Record<string, VoiceInfo[]> = {
  supertonic: Array.from({ length: 10 }, (_, i) => ({ id: String(i), name: String(i + 1), woman: i < 5 })),
  'kokoro-es': people('ef_dora:Dora', 'em_alex:Alex em_santa:Santa'),
  'kokoro-en': people('af_heart:Heart af_bella:Bella af_nicole:Nicole af_aoede:Aoede af_kore:Kore af_sarah:Sarah', 'am_michael:Michael am_fenrir:Fenrir am_puck:Puck'),
  pocket: people('lola:Lola alba:Alba anna:Anna vera:Vera caro_davy:Caro estelle:Estelle', 'marius:Marius charles:Charles giovanni:Giovanni bill_boerst:Bill peter_yearsley:Peter'),
}

/** Kokoro's voices are of one language; the others speak all of theirs. */
export const voiceSet = (engine: EngineId, lang: string) => (engine === 'kokoro' ? `kokoro-${lang === 'en' ? 'en' : 'es'}` : engine)
export const voicesOf = (set: string): VoiceInfo[] => VOICES[set] ?? []
export const VOICE_SETS = Object.keys(VOICES)

export interface Speaker {
  engine: Engine
  pack: string
}

const speaks = (engine: Engine, lang: string, ready: Set<string>): Speaker | null => {
  const pack = engine.packs.find((p) => ready.has(p.id) && p.langs.includes(lang))
  return pack ? { engine, pack: pack.id } : null
}

/** Who reads a language: the chosen one, or another that is here and can. */
export function speakerFor(lang: string, chosen: EngineId, status: VoiceStatus[]): Speaker | null {
  const ready = new Set(status.filter((s) => s.installed).map((s) => s.id))
  return speaks(engineOf(chosen), lang, ready) ?? ENGINES.map((e) => speaks(e, lang, ready)).find((s) => s !== null) ?? null
}
