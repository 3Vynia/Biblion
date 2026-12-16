// How books are read aloud: the voices and what can be chosen of them.

import { msg } from '../i18n.svelte'
import { ENGINES, VOICE_SETS, voiceSet, voicesOf, type EngineId } from './catalog'

export type VoiceStyle = 'natural' | 'mystery'
export type VoiceQuality = 'auto' | 'fast' | 'high'

export interface VoiceSettings {
  engine: EngineId
  style: VoiceStyle
  /** The voice of each style, in each set of voices (see the catalog). */
  voices: Record<string, Record<VoiceStyle, string>>
  /** How Kokoro says the Spanish “c” and “z”. */
  accent: 'spain' | 'america'
  speed: number
  quality: VoiceQuality
  /** Seconds of silence between paragraphs. */
  pause: number
  /** 1 is as loud as it comes. */
  volume: number
  /** Lower the ambience while the voice speaks. */
  duck: boolean
  /** Languages chosen by hand, by book: what files say is often wrong. */
  languages: Record<string, string>
}

export const DEFAULT_VOICE: VoiceSettings = {
  engine: 'supertonic',
  style: 'natural',
  voices: {
    supertonic: { natural: '0', mystery: '6' },
    'kokoro-es': { natural: 'ef_dora', mystery: 'em_alex' },
    'kokoro-en': { natural: 'af_heart', mystery: 'am_fenrir' },
    pocket: { natural: 'lola', mystery: 'charles' },
  },
  accent: 'america',
  speed: 1,
  quality: 'auto',
  pause: 0.6,
  volume: 1,
  duck: true,
  languages: {},
}

export const VOICE_SPEED = { min: 0.7, max: 1.8, step: 0.05 }
export const VOICE_PAUSE = { min: 0, max: 2, step: 0.1 }
export const VOICE_VOLUME = { min: 0.3, max: 1.5, step: 0.05 }
/** Books whose language is remembered; the oldest is forgotten first. */
const MAX_LANGUAGES = 300

/** The ones some model speaks. */
export const VOICE_LANGUAGES: string[] = [...new Set(ENGINES.flatMap((e) => e.packs.flatMap((p) => p.langs)))].sort()

/**
 * What a style does to the voice. The pitch goes down by playing the sound
 * slower, so the voice is asked to speak a bit faster to make up for it.
 */
export const STYLES: Record<VoiceStyle, { label: string; hint: string; rate: number; speed: number; pauses: number; echo: number; bass: number }> = {
  natural: { label: msg('Natural'), hint: msg('The voice as it is'), rate: 1, speed: 1, pauses: 1, echo: 0, bass: 0 },
  mystery: { label: msg('Mystery||voice'), hint: msg('Deep and slow, with an echo'), rate: 0.92, speed: 0.98, pauses: 1.6, echo: 0.2, bass: 4 },
}

/** "spa", "es-MX" or "ES" → "es"; null when the voices do not speak it. */
export function voiceLanguage(code: string | null | undefined): string | null {
  if (!code) return null
  try {
    const l = new Intl.Locale(code.trim().replace('_', '-')).language
    return VOICE_LANGUAGES.includes(l) ? l : null
  } catch {
    return null
  }
}

export function normalizeVoice(raw: unknown): VoiceSettings {
  const r = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>
  const d = DEFAULT_VOICE
  const number = (v: unknown, { min, max }: { min: number; max: number }, or: number) =>
    typeof v === 'number' && Number.isFinite(v) ? Math.round(Math.min(max, Math.max(min, v)) * 100) / 100 : or
  const voices = (r.voices && typeof r.voices === 'object' ? r.voices : {}) as Record<string, unknown>
  const voice = (set: string, style: VoiceStyle) => {
    // Before there were more models, only the numbers of the first one.
    const v = set === 'supertonic' && typeof voices[style] === 'number' ? String(voices[style]) : (voices[set] as Record<string, unknown> | undefined)?.[style]
    return voicesOf(set).find((x) => x.id === v)?.id ?? d.voices[set][style]
  }
  const languages = r.languages && typeof r.languages === 'object' ? Object.entries(r.languages as Record<string, unknown>) : []
  return {
    engine: ENGINES.find((e) => e.id === r.engine)?.id ?? d.engine,
    style: r.style === 'mystery' ? 'mystery' : 'natural',
    voices: Object.fromEntries(VOICE_SETS.map((set) => [set, { natural: voice(set, 'natural'), mystery: voice(set, 'mystery') }])),
    accent: r.accent === 'spain' || r.accent === 'america' ? r.accent : d.accent,
    speed: number(r.speed, VOICE_SPEED, d.speed),
    quality: r.quality === 'fast' || r.quality === 'high' ? r.quality : 'auto',
    pause: number(r.pause, VOICE_PAUSE, d.pause),
    volume: number(r.volume, VOICE_VOLUME, d.volume),
    duck: typeof r.duck === 'boolean' ? r.duck : d.duck,
    languages: Object.fromEntries(languages.filter((e): e is [string, string] => VOICE_LANGUAGES.includes(e[1] as string)).slice(-MAX_LANGUAGES)),
  }
}

/** What to ask for, besides the words. */
export function voiceOf(s: VoiceSettings, engine: EngineId, lang: string) {
  return { voice: s.voices[voiceSet(engine, lang)][s.style], lang: engine === 'kokoro' && lang === 'es' && s.accent === 'america' ? 'es-419' : lang }
}
