// Backup actions shared by Settings: save, restore (after a preview and a
// confirmation), and export every note as Markdown.

import { tr, trn } from './i18n.svelte'
import { open, save } from '@tauri-apps/plugin-dialog'
import { api } from './api'
import { confirm } from './dialog.svelte'
import { formatCount, formatDate } from './format'
import { annotationsToMarkdown } from './highlights'
import type { AnnotationEntry, BackupSummary, RestoreReport } from './types'

const today = () => new Date().toISOString().slice(0, 10)

/** Asks where to save and writes a backup there. Null when cancelled. */
export async function backUpNow(): Promise<BackupSummary | null> {
  const path = await save({
    title: tr('Save a backup'),
    defaultPath: `biblion-backup-${today()}.json`,
    filters: [{ name: tr('Biblion backup'), extensions: ['json'] }],
  })
  if (!path) return null
  return api.exportBackup(path)
}

/** The lines of a restore preview or result, in plain words. */
export function describe(r: RestoreReport): string[] {
  const lines: string[] = []
  const add = (n: number, line: string) => n > 0 && lines.push(line)
  add(r.annotations, trn(r.annotations, '{n} highlight or note', '{n} highlights and notes'))
  add(r.progress, trn(r.progress, '{n} book with newer progress', '{n} books with newer progress'))
  add(r.shelves_created, trn(r.shelves_created, '{n} new collection', '{n} new collections'))
  add(r.shelf_books, trn(r.shelf_books, '{n} book added to a collection', '{n} books added to collections'))
  add(r.marks, trn(r.marks, '{n} favourite or rating', '{n} favourites and ratings'))
  add(r.reading_days, trn(r.reading_days, '{n} day of reading time', '{n} days of reading time'))
  const edits = r.edits ?? 0
  add(edits, trn(edits, '{n} book with edited details', '{n} books with edited details'))
  return lines
}

/**
 * Restores a backup file: shows what it would change, asks, then merges it.
 * Returns the report, or null when the user stopped.
 */
export async function restoreFrom(path: string, withSettings: boolean): Promise<RestoreReport | null> {
  const preview = await api.inspectBackup(path)
  const r = preview.report
  const changes = describe(r)
  const found = trn(r.books, '{found} of its {n} book is in this library.', '{found} of its {n} books are in this library.', { found: formatCount(r.matched) })
  const missing = r.matched < r.books ? '\n' + tr('Not found: {titles}', { titles: r.missing_samples.join(', ') + (r.books - r.matched > r.missing_samples.length ? '…' : '') }) : ''
  const settings = withSettings && preview.has_settings ? '\n' + tr('Your preferences (reading, appearance, ambience) are replaced by the backup’s.') : ''
  const ok = await confirm({
    title: tr('Restore the backup of {date}?', { date: formatDate(preview.created_at) }),
    message: changes.length
      ? `${found}${missing}\n\n${tr('It adds:')}\n• ${changes.join('\n• ')}${settings}\n\n${tr('Nothing in your library is deleted.')}`
      : `${found}${missing}\n\n${tr('Your library already has everything in it.')}${settings}`,
    confirmLabel: tr('Restore'),
  })
  if (!ok) return null
  return api.restoreBackup(path, withSettings && preview.has_settings)
}

export async function pickBackupFile(): Promise<string | null> {
  const path = await open({ title: tr('Choose a backup'), multiple: false, filters: [{ name: tr('Biblion backup'), extensions: ['json'] }] })
  return typeof path === 'string' ? path : null
}

/** Every highlight and note in the library, as one Markdown document. */
export async function notesMarkdown(): Promise<{ text: string; books: number; notes: number }> {
  const all: AnnotationEntry[] = []
  for (let offset = 0; ; offset += 500) {
    const page = await api.listAnnotations({ kind: 'highlight', offset, limit: 500 })
    all.push(...page.items)
    if (all.length >= page.total || page.items.length === 0) break
  }
  const byBook = new Map<number, AnnotationEntry[]>()
  for (const e of all) byBook.set(e.annotation.book_id, [...(byBook.get(e.annotation.book_id) ?? []), e])
  const sections = [...byBook.values()]
    .sort((a, b) => a[0].book_title.localeCompare(b[0].book_title))
    .map((entries) =>
      annotationsToMarkdown(
        entries[0].book_title,
        entries[0].book_authors,
        entries.map((e) => e.annotation).sort((a, b) => a.percent - b.percent),
      ),
    )
  return { text: sections.join('\n---\n\n'), books: byBook.size, notes: all.length }
}

export async function exportNotes(): Promise<{ books: number; notes: number } | null> {
  const { text, books, notes } = await notesMarkdown()
  if (notes === 0) {
    await confirm({ title: tr('No notes yet'), message: tr('Highlight passages while reading and they can be exported here.'), confirmLabel: 'OK' })
    return null
  }
  const path = await save({
    title: tr('Export notes'),
    defaultPath: `biblion-notes-${today()}.md`,
    filters: [{ name: 'Markdown', extensions: ['md'] }],
  })
  if (!path) return null
  await api.saveTextFile(path, text)
  return { books, notes }
}
