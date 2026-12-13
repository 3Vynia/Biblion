// Highlight colours, shared by the reader and the Notes screen.

import { msg, tr } from './i18n.svelte'

export const HIGHLIGHT_COLORS = {
  yellow: { label: msg('Yellow'), value: '#f4cf3d' },
  green: { label: msg('Green'), value: '#6fcf82' },
  blue: { label: msg('Blue'), value: '#5fb0f2' },
  pink: { label: msg('Pink'), value: '#f28bb3' },
  purple: { label: msg('Purple'), value: '#ad8bf2' },
} as const

export type HighlightColor = keyof typeof HIGHLIGHT_COLORS

export const DEFAULT_HIGHLIGHT: HighlightColor = 'yellow'

export function highlightValue(color: string | null | undefined): string {
  return HIGHLIGHT_COLORS[(color ?? DEFAULT_HIGHLIGHT) as HighlightColor]?.value ?? HIGHLIGHT_COLORS.yellow.value
}

/** Markdown for a book's annotations, in reading order. */
export function annotationsToMarkdown(
  title: string,
  authors: string[],
  items: { kind: string; text: string; note: string | null; chapter: string | null; locator?: string }[],
): string {
  const lines = [`# ${title}`, authors.length ? `*${authors.join(', ')}*` : '', '']
  let chapter: string | null = null
  for (const a of items.filter((i) => i.kind === 'highlight')) {
    if (a.chapter && a.chapter !== chapter) {
      chapter = a.chapter
      lines.push(`## ${chapter}`, '')
    }
    const page = /^page:(\d+)/.exec(a.locator ?? '')?.[1]
    const where = page === undefined ? '' : tr('Page {page}', { page: Number(page) + 1 })
    lines.push(...(a.text || tr('Marked area')).split('\n').map((l) => `> ${l}`))
    if (where) lines.push('>', `> — ${where}`)
    if (a.note) lines.push('', a.note)
    lines.push('')
  }
  return lines.join('\n').replace(/\n{3,}/g, '\n\n').trim() + '\n'
}
