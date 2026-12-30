// Interface preferences: theme, accent colour, motion, sidebar and grid.
// Saved to settings.json through the backend and applied to <html>.

import { AUDIO_RATIO, type AudioLook } from './audioArt'
import { msg } from './i18n.svelte'
import { api } from './api'
import { DEFAULT_VOICE, normalizeVoice, type VoiceSettings } from './narrator/settings'
import { DEFAULT_GESTURES, normalizeGestures, type GestureSettings } from './gestures'
import { i18n, LANGUAGES } from './i18n.svelte'
import { PINNABLE, type Section } from './nav.svelte'

export type ThemeMode = 'system' | 'light' | 'dark'
export type CoverSize = 'small' | 'medium' | 'large'
export type AccentId = 'amber' | 'teal' | 'indigo' | 'rose' | 'forest' | 'plum'

/** How much Biblion moves: still, gentle, or every touch of light. */
export type Effects = 'none' | 'subtle' | 'full'

export interface UiSettings {
  /** "system", or the code of a language Biblion speaks. */
  language: string
  theme: ThemeMode
  accent: AccentId
  effects: Effects
  sidebarCollapsed: boolean
  /** Sections kept in the menu besides their group, in the order pinned. */
  pinned: Section[]
  /** The library-wide search always on top; otherwise it waits for Ctrl+K. */
  searchAlways: boolean
  /** Manga sources for adults are listed; hidden until asked. */
  mangaAdult: boolean
  coverSize: CoverSize
  showCaptions: boolean
  /** How audiobooks are drawn. */
  audioLook: AudioLook
  scanOnStartup: boolean
  /**
   * Ask Wiktionary when no offline dictionary knows a word. Anything online
   * starts off; the old `onlineDictionary`, saved as on by default, is ignored.
   */
  onlineWords: boolean
  /** Books to finish this year (0: no goal). */
  readingGoal: number
  /** Minutes to read each day (0: no goal). */
  dailyGoal: number
  /** Pages to turn each week (0: no goal). */
  weeklyPages: number
  /** Speed of audiobooks (1: as recorded). */
  listenSpeed: number
  /** Seconds an audiobook goes back, and forward. */
  listenBack: number
  listenForward: number
  /** How books are read aloud. */
  voice: VoiceSettings
  /** What the touchpad and the mouse do. */
  gestures: GestureSettings
  /** The last version whose news were shown ('' before any). */
  seenVersion: string
}

export const DEFAULT_UI: UiSettings = {
  language: 'system',
  theme: 'system',
  accent: 'amber',
  effects: 'full',
  sidebarCollapsed: false,
  pinned: [],
  searchAlways: true,
  mangaAdult: false,
  coverSize: 'medium',
  showCaptions: true,
  audioLook: 'disc',
  scanOnStartup: true,
  onlineWords: false,
  readingGoal: 0,
  dailyGoal: 0,
  weeklyPages: 0,
  listenSpeed: 1,
  listenBack: 15,
  listenForward: 30,
  voice: DEFAULT_VOICE,
  gestures: DEFAULT_GESTURES,
  seenVersion: '',
}

/** Light / dark variants of each accent. */
export const ACCENTS: Record<AccentId, { label: string; light: string; dark: string }> = {
  amber: { label: msg('Amber'), light: '#9a6b1f', dark: '#d9a24a' },
  teal: { label: msg('Teal'), light: '#0f766e', dark: '#2dd4bf' },
  indigo: { label: msg('Indigo'), light: '#4f46e5', dark: '#818cf8' },
  rose: { label: msg('Rose'), light: '#be185d', dark: '#f472b6' },
  forest: { label: msg('Forest'), light: '#3f6212', dark: '#a3e635' },
  plum: { label: msg('Plum'), light: '#7e22ce', dark: '#c084fc' },
}

export const COVER_WIDTH: Record<CoverSize, number> = { small: 118, medium: 150, large: 196 }

const SAVE_DELAY_MS = 300

export function normalizeUi(raw: unknown): UiSettings {
  const r = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>
  const pick = <T extends string>(v: unknown, options: readonly T[], d: T): T => (options.includes(v as T) ? (v as T) : d)
  const bool = (v: unknown, d: boolean) => (typeof v === 'boolean' ? v : d)
  const d = DEFAULT_UI
  const whole = (v: unknown, max: number, fallback: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(max, Math.max(0, Math.round(v))) : fallback)
  return {
    language: pick(r.language, LANGUAGES.map((l) => l.code), d.language),
    theme: pick(r.theme, ['system', 'light', 'dark'] as const, d.theme),
    accent: pick(r.accent, Object.keys(ACCENTS) as AccentId[], d.accent),
    // Before the levels there was one switch: off meant still.
    effects: pick(r.effects, ['none', 'subtle', 'full'] as const, r.animations === false ? 'none' : d.effects),
    sidebarCollapsed: bool(r.sidebarCollapsed, d.sidebarCollapsed),
    pinned: Array.isArray(r.pinned) ? [...new Set(r.pinned as Section[])].filter((s) => PINNABLE.includes(s)) : [],
    searchAlways: bool(r.searchAlways, d.searchAlways),
    mangaAdult: bool(r.mangaAdult, d.mangaAdult),
    coverSize: pick(r.coverSize, ['small', 'medium', 'large'] as const, d.coverSize),
    showCaptions: bool(r.showCaptions, d.showCaptions),
    audioLook: pick(r.audioLook, ['disc', 'cassette', 'classic'] as const, d.audioLook),
    scanOnStartup: bool(r.scanOnStartup, d.scanOnStartup),
    onlineWords: bool(r.onlineWords, d.onlineWords),
    readingGoal:
      typeof r.readingGoal === 'number' && Number.isFinite(r.readingGoal) ? Math.min(1000, Math.max(0, Math.round(r.readingGoal))) : d.readingGoal,
    dailyGoal: whole(r.dailyGoal, 600, d.dailyGoal),
    weeklyPages: whole(r.weeklyPages, 10_000, d.weeklyPages),
    listenSpeed:
      typeof r.listenSpeed === 'number' && Number.isFinite(r.listenSpeed) ? Math.min(3, Math.max(0.5, Math.round(r.listenSpeed * 20) / 20)) : d.listenSpeed,
    listenBack: whole(r.listenBack, 120, d.listenBack) || d.listenBack,
    listenForward: whole(r.listenForward, 300, d.listenForward) || d.listenForward,
    voice: normalizeVoice(r.voice),
    gestures: normalizeGestures(r.gestures),
    seenVersion: typeof r.seenVersion === 'string' && r.seenVersion.length < 40 ? r.seenVersion : '',
  }
}

class UiStore {
  value = $state<UiSettings>({ ...DEFAULT_UI })
  systemDark = $state(typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches)
  #timer: ReturnType<typeof setTimeout> | undefined
  #language: string | undefined

  get dark() {
    return this.value.theme === 'dark' || (this.value.theme === 'system' && this.systemDark)
  }

  /** Nothing was kept yet: Biblion opens for the first time. */
  fresh = false

  async load() {
    if (typeof matchMedia === 'function') {
      matchMedia('(prefers-color-scheme: dark)').addEventListener('change', (e) => {
        this.systemDark = e.matches
        this.apply()
      })
    }
    try {
      const stored = await api.getUiSettings()
      this.fresh = stored == null
      this.value = normalizeUi(stored)
    } catch (e) {
      console.error('could not load interface settings', e)
    }
    this.apply()
  }

  /** Reads the settings again (after restoring a backup). */
  async reload() {
    this.value = normalizeUi(await api.getUiSettings())
    this.apply()
  }

  update(patch: Partial<UiSettings>) {
    this.value = normalizeUi({ ...this.value, ...patch })
    this.apply()
    clearTimeout(this.#timer)
    const snapshot = $state.snapshot(this.value)
    this.#timer = setTimeout(
      () => api.setUiSettings(snapshot).catch((e) => console.error('could not save interface settings', e)),
      SAVE_DELAY_MS,
    )
  }

  /** Pushes the settings to <html> as attributes and CSS variables. */
  apply() {
    const root = document.documentElement
    const v = this.value
    if (v.language !== this.#language) {
      this.#language = v.language
      i18n.use(v.language).catch((e) => console.error('could not load the language', e))
    }
    if (v.theme === 'system') root.removeAttribute('data-theme')
    else root.setAttribute('data-theme', v.theme)
    root.classList.toggle('no-motion', v.effects === 'none')
    root.dataset.effects = v.effects
    const accent = ACCENTS[v.accent][this.dark ? 'dark' : 'light']
    root.style.setProperty('--audio-ratio', String(AUDIO_RATIO[v.audioLook]))
    root.style.setProperty('--accent', accent)
    root.style.setProperty('--accent-strong', `color-mix(in srgb, ${accent} 85%, ${this.dark ? 'white' : 'black'})`)
    root.style.setProperty('--accent-soft', `color-mix(in srgb, ${accent} ${this.dark ? 16 : 12}%, transparent)`)
  }
}

export const ui = new UiStore()

/** Whether an audiobook is drawn as an object, and not as a plain cover. */
export const asObject = (audio: boolean) => audio && ui.value.audioLook !== 'classic'
