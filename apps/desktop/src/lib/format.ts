// Small display helpers.

import { formatNumber, i18n, msg, tr } from './i18n.svelte'
import type { Format } from './types'

export const FORMAT_LABEL: Record<Format, string> = {
  epub: 'EPUB',
  pdf: 'PDF',
  mobi: 'MOBI',
  azw3: 'AZW3',
  cbz: 'CBZ',
  cbr: 'CBR',
  fb2: 'FB2',
  txt: 'TXT',
  docx: 'DOCX',
  odt: 'ODT',
  rtf: 'RTF',
  djvu: 'DjVu',
  cb7: 'CB7',
  cbt: 'CBT',
  audio: msg('Audiobook'),
}

/** Formats the built-in reader can open in this version. */
export const READABLE: ReadonlySet<Format> = new Set(Object.keys(FORMAT_LABEL) as Format[])

/** Audiobooks are listened to, the rest is read. */
export const isAudio = (f: Format) => f === 'audio'

export const isComic = (f: Format) => f === 'cbz' || f === 'cbr' || f === 'cb7' || f === 'cbt'

/** Comics and scanned books are pictures of pages, shown in their own reader. */
export const isPaged = (f: Format) => isComic(f) || f === 'djvu'

/** Text documents reach the reader already turned into an EPUB. */
export const isDocument = (f: Format) => f === 'txt' || f === 'docx' || f === 'odt' || f === 'rtf'

export function formatBytes(n: number): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let i = 0
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024
    i++
  }
  const digits = i === 0 ? 0 : 1
  return `${n.toLocaleString(i18n.locale, { minimumFractionDigits: digits, maximumFractionDigits: digits })} ${units[i]}`
}

export function formatCount(n: number): string {
  return formatNumber(n)
}

export function formatDuration(ms: number): string {
  const s = Math.round(ms / 1000)
  if (s < 60) return `${s} s`
  return tr('{m} min {s} s', { m: Math.floor(s / 60), s: s % 60 })
}

export function formatDate(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toLocaleDateString(i18n.locale, { year: 'numeric', month: 'short', day: 'numeric' })
}

/** Stable colour for books without a cover, derived from the title. */
export function placeholderHue(text: string): number {
  let h = 0
  for (let i = 0; i < text.length; i++) h = (h * 31 + text.charCodeAt(i)) | 0
  return Math.abs(h) % 360
}

/** Plain text from an OPF description, which may contain HTML. Never rendered as HTML. */
export function plainText(html: string): string {
  const doc = new DOMParser().parseFromString(html, 'text/html')
  return (doc.body.textContent ?? '').replace(/\s+\n/g, '\n').trim()
}

/** MARC relator codes used by EPUB, as readable roles. */
const ROLES: Record<string, string> = {
  trl: msg('Translated by'),
  ill: msg('Illustrated by'),
  edt: msg('Edited by'),
  nrt: msg('Narrated by'),
  aui: msg('Introduction by'),
  aft: msg('Afterword by'),
  ann: msg('Annotated by'),
  art: msg('Art by'),
  cov: msg('Cover by'),
  pht: msg('Photographs by'),
  com: msg('Compiled by'),
  bkp: msg('Produced by'),
  pbl: msg('Published by'),
  ctb: msg('With contributions by'),
}

const roleText = (code: string) => {
  const role = ROLES[code.toLowerCase()]
  return role && tr(role)
}

export function roleLabel(code: string): string {
  return roleText(code) ?? (code ? `${code.charAt(0).toUpperCase()}${code.slice(1)}` : tr('Contributor'))
}

/** "es" → "Spanish", "pt-BR" → "Portuguese (Brazil)"; unknown codes are returned as-is. */
export function languageName(code: string | null | undefined): string {
  if (!code) return ''
  try {
    const name = new Intl.DisplayNames([i18n.locale], { type: 'language' }).of(code.trim()) ?? code
    return name.charAt(0).toLocaleUpperCase(i18n.locale) + name.slice(1)
  } catch {
    return code
  }
}

/** "2007-03-27" → "March 27, 2007"; "2007" stays "2007"; free text is kept. */
export function formatPublished(value: string | null | undefined): string {
  if (!value) return ''
  const v = value.trim()
  if (/^\d{4}$/.test(v)) return v
  const m = /^(\d{4})-(\d{2})(?:-(\d{2}))?/.exec(v)
  if (!m) return v
  const [, y, mo, d] = m
  const date = new Date(Date.UTC(Number(y), Number(mo) - 1, d ? Number(d) : 1))
  if (Number.isNaN(date.getTime())) return v
  return date.toLocaleDateString(i18n.locale, { year: 'numeric', month: 'long', ...(d ? { day: 'numeric' } : {}), timeZone: 'UTC' })
}

const ID_LABELS: Record<string, string> = {
  isbn: 'ISBN',
  uuid: 'UUID',
  asin: 'ASIN',
  doi: 'DOI',
  calibre: 'Calibre',
  google: 'Google Books',
}

export const identifierLabel = (scheme: string) => ID_LABELS[scheme] ?? scheme.toUpperCase()

/** Compact duration for small tiles: "45m", "1h 14m", "12h". */
export function formatMinutesShort(min: number): string {
  const m = Math.max(1, Math.round(min))
  if (m < 60) return `${m}m`
  const h = Math.floor(m / 60)
  const rest = m % 60
  return rest && h < 10 ? `${h}h ${rest}m` : `${h}h`
}
