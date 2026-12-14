// How books are read aloud: the voices and what can be chosen of them.

import { msg } from '../i18n.svelte'

export type VoiceStyle = 'natural' | 'mystery'
export type VoiceQuality = 'auto' | 'fast' | 'high'

export interface VoiceSettings {
  style: VoiceStyle
  /** The voice of each style, 0 to 9. */
  voices: Record<VoiceStyle, number>
  speed: number
  quality: VoiceQuality
  /** Seconds of silence between paragraphs. */
  pause: number
  /** Lower the ambience while the voice speaks. */
  duck: boolean
  /** Languages chosen by hand, by book: what files say is often wrong. */
  languages: Record<string, string>
}

export const DEFAULT_VOICE: VoiceSettings = {
  style: 'natural',
  voices: { natural: 0, mystery: 6 },
  speed: 1,
  quality: 'auto',
  pause: 0.6,
  duck: true,
  languages: {},
}

/** The first five are women's voices and the rest men's. */
export const VOICE_COUNT = 10
export const isWoman = (voice: number) => voice < 5

export const VOICE_SPEED = { min: 0.7, max: 1.8, step: 0.05 }
export const VOICE_PAUSE = { min: 0, max: 2, step: 0.1 }
/** Books whose language is remembered; the oldest is forgotten first. */
const MAX_LANGUAGES = 300

/** Same list as `LANGUAGES` in crates/biblion-voice. */
export const VOICE_LANGUAGES = [
  'ar', 'bg', 'cs', 'da', 'de', 'el', 'en', 'es', 'et', 'fi', 'fr', 'hi', 'hr', 'hu', 'id', 'it',
  'ja', 'ko', 'lt', 'lv', 'nl', 'pl', 'pt', 'ro', 'ru', 'sk', 'sl', 'sv', 'tr', 'uk', 'vi',
]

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
  const voice = (v: unknown, or: number) => (Number.isInteger(v) && (v as number) >= 0 && (v as number) < VOICE_COUNT ? (v as number) : or)
  const languages = r.languages && typeof r.languages === 'object' ? Object.entries(r.languages as Record<string, unknown>) : []
  return {
    style: r.style === 'mystery' ? 'mystery' : 'natural',
    voices: { natural: voice(voices.natural, d.voices.natural), mystery: voice(voices.mystery, d.voices.mystery) },
    speed: number(r.speed, VOICE_SPEED, d.speed),
    quality: r.quality === 'fast' || r.quality === 'high' ? r.quality : 'auto',
    pause: number(r.pause, VOICE_PAUSE, d.pause),
    duck: typeof r.duck === 'boolean' ? r.duck : d.duck,
    languages: Object.fromEntries(languages.filter((e): e is [string, string] => VOICE_LANGUAGES.includes(e[1] as string)).slice(-MAX_LANGUAGES)),
  }
}
