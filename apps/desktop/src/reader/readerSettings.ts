// Reader preferences: defaults, validation of stored values, and how they
// turn into foliate-js renderer attributes and book CSS. Pure functions.

import { msg, tr } from '../lib/i18n.svelte'

export type ThemeId = 'day' | 'sepia' | 'night' | 'console'
export type FontId = 'publisher' | 'serif' | 'sans' | 'mono'
export type Flow = 'paginated' | 'scrolled'
export type Spread = 'auto' | 'single'
export type Margin = 'narrow' | 'normal' | 'wide'
export type ComicMode = 'pages' | 'strip'
export type ComicFit = 'screen' | 'width' | 'height'
export type ComicSpread = 'auto' | 'single'
export type ComicDirection = 'ltr' | 'rtl'
export type StripWidth = 'narrow' | 'normal' | 'full'
export type Gap = 'none' | 'small'
export type PdfFit = 'width' | 'page'
/** What is done to the pages themselves, whatever the background. */
export type PageColor = 'original' | 'white' | 'warm' | 'ink' | 'inverted'

/** How pages that are pictures are shown. */
export interface PagedSettings {
  /** One or two pages at a time, or a continuous vertical strip. */
  mode: ComicMode
  fit: ComicFit
  spread: ComicSpread
  /** `rtl` for manga: pages and arrows run right to left. */
  direction: ComicDirection
  stripWidth: StripWidth
  /** Between the pages of the strip. */
  gap: Gap
  /** Of what surrounds the pages; they keep their colours. */
  theme: ThemeId
  color: PageColor
  /** Percent. */
  brightness: number
}

/** Comics, and scanned books (DjVu). */
export type PagedKind = 'comic' | 'scan'
type Prefixed<K extends PagedKind> = { [P in keyof PagedSettings as `${K}${Capitalize<P>}`]: PagedSettings[P] }

export interface ReaderSettings extends Prefixed<'comic'>, Prefixed<'scan'> {
  /** Of books made of text; PDF files, comics and scans have their own. */
  theme: ThemeId
  font: FontId
  /** Percent of the book's own size. */
  fontSize: number
  lineHeight: number
  margin: Margin
  justify: boolean
  hyphenate: boolean
  flow: Flow
  /** `auto` shows two pages side by side when the window is wide enough. */
  spread: Spread
  pdfFit: PdfFit
  pdfGap: Gap
  pdfTheme: ThemeId
  pdfColor: PageColor
  pdfBrightness: number
}

export const DEFAULT_SETTINGS: ReaderSettings = {
  theme: 'day',
  font: 'publisher',
  fontSize: 100,
  lineHeight: 1.5,
  margin: 'normal',
  justify: true,
  hyphenate: true,
  flow: 'paginated',
  spread: 'auto',
  comicMode: 'pages',
  comicFit: 'screen',
  comicSpread: 'auto',
  comicDirection: 'ltr',
  comicStripWidth: 'normal',
  comicGap: 'none',
  comicTheme: 'night',
  comicColor: 'original',
  comicBrightness: 100,
  scanMode: 'pages',
  scanFit: 'screen',
  scanSpread: 'auto',
  scanDirection: 'ltr',
  scanStripWidth: 'normal',
  scanGap: 'small',
  scanTheme: 'night',
  scanColor: 'original',
  scanBrightness: 100,
  pdfFit: 'width',
  pdfGap: 'small',
  pdfTheme: 'day',
  pdfColor: 'original',
  pdfBrightness: 100,
}

const KEYS = Object.keys(DEFAULT_SETTINGS) as (keyof ReaderSettings)[]
/** The settings of each kind of book, to put back one without the others. */
export const GROUPS = {
  comic: KEYS.filter((k) => k.startsWith('comic')),
  scan: KEYS.filter((k) => k.startsWith('scan')),
  pdf: KEYS.filter((k) => k.startsWith('pdf')),
  text: KEYS.filter((k) => !/^(comic|scan|pdf)/.test(k)),
}

const PAGED = ['mode', 'fit', 'spread', 'direction', 'stripWidth', 'gap', 'theme', 'color', 'brightness'] as const
const prefixed = (kind: PagedKind, name: string) => kind + name[0].toUpperCase() + name.slice(1)

export function pagedSettings(s: ReaderSettings, kind: PagedKind): PagedSettings {
  return Object.fromEntries(PAGED.map((p) => [p, s[prefixed(kind, p) as keyof ReaderSettings]])) as unknown as PagedSettings
}

export function pagedPatch(kind: PagedKind, patch: Partial<PagedSettings>): Partial<ReaderSettings> {
  return Object.fromEntries(Object.entries(patch).map(([k, v]) => [prefixed(kind, k), v]))
}

export const FONT_SIZE = { min: 60, max: 250, step: 10 }
export const LINE_HEIGHT = { min: 1.0, max: 2.4, step: 0.1 }
export const BRIGHTNESS = { min: 40, max: 130, step: 5 }

export interface Theme {
  label: string
  bg: string
  fg: string
  link: string
  /** Colours for the reader's own toolbars. */
  chrome: string
  chromeBorder: string
  muted: string
  dark: boolean
}

export const THEMES: Record<ThemeId, Theme> = {
  day: { label: msg('Day'), bg: '#fdfbf6', fg: '#1f1b16', link: '#8a5a12', chrome: '#f6f1e7', chromeBorder: '#ddd0b8', muted: '#7a6b5a', dark: false },
  sepia: { label: msg('Sepia'), bg: '#f3e9d2', fg: '#4a3a28', link: '#7a4a10', chrome: '#eadcbd', chromeBorder: '#d4c29c', muted: '#7d6a50', dark: false },
  night: { label: msg('Night'), bg: '#1d1f22', fg: '#d0ccc4', link: '#d9a95b', chrome: '#25282c', chromeBorder: '#383c42', muted: '#8d8a84', dark: true },
  console: { label: msg('Console'), bg: '#000000', fg: '#a8a8a8', link: '#c9a050', chrome: '#0c0c0c', chromeBorder: '#262626', muted: '#6e6e6e', dark: true },
}

export const PAGE_COLORS: Record<PageColor, { label: string; filter: string; /** Of a page not drawn yet. */ paper: string }> = {
  original: { label: msg('Original'), filter: '', paper: '#ffffff' },
  white: { label: msg('White'), filter: 'contrast(1.15) brightness(1.08)', paper: '#ffffff' },
  warm: { label: msg('Warm'), filter: 'brightness(0.8) sepia(0.5) brightness(1.06)', paper: '#feeed1' },
  ink: { label: msg('Ink'), filter: 'grayscale(1) contrast(1.2)', paper: '#ffffff' },
  inverted: { label: msg('Inverted'), filter: 'invert(0.9) hue-rotate(180deg)', paper: '#1a1a1a' },
}

/** The CSS filter of the pages. */
export function pageFilter(color: PageColor, brightness: number): string {
  // Inverted pages get darker with a higher brightness unless it comes last.
  return [PAGE_COLORS[color].filter, brightness === 100 ? '' : `brightness(${brightness}%)`].filter(Boolean).join(' ') || 'none'
}

export const FONTS: Record<FontId, { label: string; stack: string | null }> = {
  publisher: { label: msg('Book'), stack: null },
  serif: { label: msg('Serif'), stack: "'Literata', 'Iowan Old Style', 'Palatino Linotype', Palatino, Georgia, serif" },
  sans: { label: msg('Sans'), stack: "'Inter', 'Noto Sans', 'Segoe UI', Roboto, system-ui, sans-serif" },
  mono: { label: msg('Mono'), stack: "'JetBrains Mono', 'DejaVu Sans Mono', ui-monospace, monospace" },
}

const MARGIN_GAP: Record<Margin, string> = { narrow: '3%', normal: '6%', wide: '10%' }

/** Narrower than this, two columns would each be too thin to read well. */
export const TWO_PAGE_MIN_WIDTH = 1200

const clamp = (n: number, min: number, max: number) => Math.min(max, Math.max(min, n))
const oneOf = <T extends string>(value: unknown, options: readonly T[], fallback: T): T =>
  options.includes(value as T) ? (value as T) : fallback

/** Stored values may be missing, from an older version, or hand-edited. */
export function normalizeSettings(raw: unknown): ReaderSettings {
  const r = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>
  const d = DEFAULT_SETTINGS
  const num = (v: unknown, fallback: number) => (typeof v === 'number' && Number.isFinite(v) ? v : fallback)
  const themes = Object.keys(THEMES) as ThemeId[]
  const theme = oneOf(r.theme, themes, d.theme)
  const colors = Object.keys(PAGE_COLORS) as PageColor[]
  // Comics and scans were always on a dark background.
  const around = THEMES[theme].dark ? theme : 'night'
  const brightness = (v: unknown) => Math.round(clamp(num(v, 100), BRIGHTNESS.min, BRIGHTNESS.max))
  // Every reader used to share one theme, and scans the settings of comics:
  // what was chosen then is kept.
  const paged = (kind: PagedKind) => {
    const of = (name: string) => r[prefixed(kind, name)] ?? (kind === 'scan' && r.scanTheme === undefined ? r[prefixed('comic', name)] : undefined)
    return pagedPatch(kind, {
      mode: oneOf(of('mode'), ['pages', 'strip'] as const, 'pages'),
      fit: oneOf(of('fit'), ['screen', 'width', 'height'] as const, 'screen'),
      spread: oneOf(of('spread'), ['auto', 'single'] as const, 'auto'),
      direction: kind === 'scan' ? 'ltr' : oneOf(of('direction'), ['ltr', 'rtl'] as const, 'ltr'),
      stripWidth: oneOf(of('stripWidth'), ['narrow', 'normal', 'full'] as const, 'normal'),
      gap: oneOf(r[prefixed(kind, 'gap')], ['none', 'small'] as const, kind === 'scan' ? 'small' : 'none'),
      theme: oneOf(r[prefixed(kind, 'theme')], themes, around),
      color: oneOf(r[prefixed(kind, 'color')], colors, 'original'),
      brightness: brightness(of('brightness')),
    }) as Prefixed<'comic'> & Prefixed<'scan'>
  }
  return {
    ...paged('comic'),
    ...paged('scan'),
    pdfFit: oneOf(r.pdfFit, ['width', 'page'] as const, d.pdfFit),
    pdfGap: oneOf(r.pdfGap, ['none', 'small'] as const, d.pdfGap),
    pdfTheme: oneOf(r.pdfTheme, themes, theme),
    pdfColor: oneOf(r.pdfColor, colors, d.pdfColor),
    pdfBrightness: brightness(r.pdfBrightness),
    theme,
    font: oneOf(r.font, Object.keys(FONTS) as FontId[], d.font),
    fontSize: Math.round(clamp(num(r.fontSize, d.fontSize), FONT_SIZE.min, FONT_SIZE.max)),
    lineHeight: Math.round(clamp(num(r.lineHeight, d.lineHeight), LINE_HEIGHT.min, LINE_HEIGHT.max) * 10) / 10,
    margin: oneOf(r.margin, ['narrow', 'normal', 'wide'] as const, d.margin),
    justify: typeof r.justify === 'boolean' ? r.justify : d.justify,
    hyphenate: typeof r.hyphenate === 'boolean' ? r.hyphenate : d.hyphenate,
    flow: oneOf(r.flow, ['paginated', 'scrolled'] as const, d.flow),
    spread: oneOf(r.spread, ['auto', 'single'] as const, d.spread),
  }
}

/** Attributes for foliate's <foliate-paginator>, given the reading area width. */
export function rendererAttributes(s: ReaderSettings, width: number): Record<string, string> {
  const twoPages = s.spread === 'auto' && s.flow === 'paginated' && width >= TWO_PAGE_MIN_WIDTH
  return {
    flow: s.flow,
    gap: MARGIN_GAP[s.margin],
    margin: s.flow === 'scrolled' ? '0px' : '40px',
    'max-inline-size': '720px',
    'max-column-count': twoPages ? '2' : '1',
  }
}

/** CSS injected into every section of the book. */
export function readerCss(s: ReaderSettings): string {
  const t = THEMES[s.theme]
  const font = FONTS[s.font].stack
  const align = s.justify ? 'justify' : 'start'
  const hyphens = s.hyphenate ? 'auto' : 'manual'
  return `
@namespace epub "http://www.idpf.org/2007/ops";
html {
  color-scheme: ${t.dark ? 'dark' : 'light'};
  background: ${t.bg} !important;
  color: ${t.fg} !important;
  font-size: ${s.fontSize}% !important;
}
body {
  background: transparent !important;
  color: inherit !important;
  ${font ? `font-family: ${font} !important;` : ''}
}
${font ? `body * { font-family: inherit !important; }\npre, code, kbd, samp, tt { font-family: ${FONTS.mono.stack} !important; }` : ''}
p, li, blockquote, dd, div {
  line-height: ${s.lineHeight} !important;
}
p, li, blockquote, dd {
  text-align: ${align} !important;
  -webkit-hyphens: ${hyphens};
  hyphens: ${hyphens};
}
a:link, a:visited { color: ${t.link} !important; }
pre { white-space: pre-wrap !important; }
::highlight(biblion-voice) { background-color: ${t.dark ? 'rgb(217 169 91 / 0.3)' : 'rgb(240 172 50 / 0.42)'}; }
img, svg, video { max-width: 100%; height: auto; }
aside[epub|type~="endnote"],
aside[epub|type~="footnote"],
aside[epub|type~="note"],
aside[epub|type~="rearnote"] { display: none; }
${t.dark ? `body *:not(a) { color: inherit !important; background-color: transparent !important; border-color: ${t.chromeBorder} !important; }
img { opacity: 0.88; }` : ''}
`
}

/** Minutes, as a short readable string ("12 min", "1 h 05 min"). */
export function formatMinutes(min: number | undefined | null): string {
  if (min === undefined || min === null || !Number.isFinite(min) || min <= 0) return ''
  const m = Math.max(1, Math.round(min))
  if (m < 60) return tr('{m} min', { m })
  return tr('{m} h {value} min', { m: Math.floor(m / 60), value: String(m % 60).padStart(2, '0') })
}
