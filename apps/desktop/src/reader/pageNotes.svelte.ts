// Highlights, notes and bookmarks of the open book, for the readers of books
// made of pages (PDF, comics and scans).

import { api } from '../lib/api'
import { confirm } from '../lib/dialog.svelte'
import { annotationsToMarkdown, HIGHLIGHT_COLORS, type HighlightColor } from '../lib/highlights'
import { tr } from '../lib/i18n.svelte'
import type { Annotation, Book, NewAnnotation } from '../lib/types'
import { contains, marksLocator, partsOf, placeLocator, type Part, type Rect } from './pageMarks'

export interface PageMark {
  annotation: Annotation
  rects: Rect[]
}

/** What is chosen and not saved yet: text, or an area when there is none. */
export interface Chosen {
  x: number
  y: number
  text: string
  parts: Part[]
}

export class PageNotes {
  annotations = $state.raw<Annotation[]>([])
  chosen = $state.raw<Chosen | null>(null)
  card = $state.raw<{ annotation: Annotation; x: number; y: number; editing: boolean } | null>(null)
  /** The next drag over a page marks an area. */
  marking = $state(false)

  readonly byPage = $derived.by(() => {
    const out = new Map<number, PageMark[]>()
    for (const annotation of this.annotations) {
      for (const { page, rects } of partsOf(annotation.locator)) out.set(page, [...(out.get(page) ?? []), { annotation, rects }])
    }
    return out
  })

  readonly #book: Book
  /** How many pages the book has. */
  readonly #count: () => number

  constructor(book: Book, count: () => number) {
    this.#book = book
    this.#count = count
  }

  async load() {
    this.annotations = this.#sorted(await api.bookAnnotations(this.#book.id).catch(() => []))
  }

  #sorted(list: Annotation[]) {
    return [...list].sort((a, b) => a.percent - b.percent || a.id - b.id)
  }

  /** The area being chosen on a page, to show it before it is saved. */
  pending(page: number): Rect[] {
    if (!this.chosen || this.chosen.text) return []
    return this.chosen.parts.find((p) => p.page === page)?.rects ?? []
  }

  async #add(draft: Pick<NewAnnotation, 'kind' | 'locator' | 'text' | 'color'>, page: number, y: number): Promise<Annotation> {
    const full: NewAnnotation = {
      ...draft,
      book_id: this.#book.id,
      note: null,
      chapter: null,
      percent: Math.min(1, (page + y) / Math.max(1, this.#count())),
    }
    const id = await api.addAnnotation(full)
    const now = Date.now() / 1000
    const added: Annotation = { ...full, id, created_at: now, updated_at: now }
    this.annotations = this.#sorted([...this.annotations, added])
    return added
  }

  async highlight(color: HighlightColor, withNote = false) {
    const chosen = this.chosen
    if (!chosen?.parts.length) return
    this.dismiss()
    window.getSelection()?.removeAllRanges()
    const first = chosen.parts[0]
    try {
      const annotation = await this.#add({ kind: 'highlight', locator: marksLocator(chosen.parts), text: chosen.text, color }, first.page, first.rects[0]?.y ?? 0)
      if (withNote) this.card = { annotation, x: chosen.x, y: chosen.y, editing: true }
    } catch (e) {
      console.error('could not save the highlight', e)
    }
  }

  async bookmark(page: number, y = 0) {
    try {
      await this.#add({ kind: 'bookmark', locator: placeLocator(page, y), text: '', color: null }, page, y)
    } catch (e) {
      console.error('could not save the bookmark', e)
    }
  }

  /** Opens the highlight under a point of a page. False when there is none. */
  openAt(page: number, at: { x: number; y: number }, clientX: number, clientY: number): boolean {
    // The last one is drawn on top.
    const hit = [...(this.byPage.get(page) ?? [])].reverse().find((m) => m.annotation.kind === 'highlight' && contains(m.rects, at.x, at.y))
    if (!hit) return false
    this.chosen = null
    this.card = { annotation: hit.annotation, x: clientX, y: clientY, editing: false }
    return true
  }

  /** Closes what floats over the page. False when there was nothing. */
  dismiss(): boolean {
    if (!this.chosen && !this.card && !this.marking) return false
    this.chosen = this.card = null
    this.marking = false
    return true
  }

  /** The pages moved: what floats over them is no longer in its place. */
  moved() {
    if (this.chosen && !this.chosen.text) this.chosen = null
    if (this.card && !(document.activeElement instanceof HTMLTextAreaElement)) this.card = null
  }

  picked(chosen: Chosen) {
    this.marking = false
    this.card = null
    this.chosen = chosen
  }

  toggleMarking() {
    const on = !this.marking
    this.dismiss()
    this.marking = on
  }

  #replace(a: Annotation) {
    this.annotations = this.annotations.map((x) => (x.id === a.id ? a : x))
    if (this.card?.annotation.id === a.id) this.card = { ...this.card, annotation: a }
  }

  async recolor(a: Annotation, color: HighlightColor) {
    if (a.color === color) return
    const ok = await confirm({
      title: tr('Change this highlight to {color}?', { color: tr(HIGHLIGHT_COLORS[color].label).toLowerCase() }),
      message: tr('Its note and place in the book stay the same.'),
      confirmLabel: tr('Change colour'),
    })
    if (!ok) return
    await api.updateAnnotation(a.id, null, color)
    this.#replace({ ...a, color })
  }

  async saveNote(a: Annotation, note: string) {
    await api.updateAnnotation(a.id, note, null)
    this.#replace({ ...a, note: note || null })
  }

  async remove(a: Annotation) {
    const bookmark = a.kind === 'bookmark'
    const where = pageLabel(a) ?? ''
    const what = a.text ? `“${a.text.length > 140 ? a.text.slice(0, 140) + '…' : a.text}”` : `${tr('Marked area')} · ${where}`
    const ok = await confirm({
      title: bookmark ? tr('Remove this bookmark?') : tr('Delete this highlight?'),
      message: bookmark ? where : `${what}${a.note ? '\n' + tr('Its note will be deleted too.') : ''}\n${tr("This can't be undone.")}`,
      confirmLabel: bookmark ? tr('Remove bookmark') : tr('Delete highlight'),
      danger: true,
    })
    if (!ok) return
    await api.deleteAnnotation(a.id)
    this.annotations = this.annotations.filter((x) => x.id !== a.id)
    if (this.card?.annotation.id === a.id) this.card = null
  }

  async copyAll() {
    const md = annotationsToMarkdown(this.#book.metadata.title ?? '', this.#book.metadata.authors, this.annotations)
    await navigator.clipboard?.writeText(md).catch(() => {})
  }
}

/** "Page 12", for annotations of books made of pages. */
export function pageLabel(a: { locator?: string }): string | null {
  const page = partsOf(a.locator)[0]?.page
  return page === undefined ? null : tr('Page {page}', { page: page + 1 })
}
