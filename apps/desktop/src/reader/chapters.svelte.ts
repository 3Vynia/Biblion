// The chapters or volumes around a book, in its series: at the end of one,
// the next opens without leaving the reader, and at the start, the one
// before. Turning past the edge shows the card first; once more opens it.

import { api } from '../lib/api'
import { READABLE } from '../lib/format'
import type { Book, BookSummary } from '../lib/types'

const DRAWN_WORDS = /\b(manga|manhwa|manhua|webtoons?|comics?|cómics?|historietas?|graphic novels?|novela gráfica|bande dessinée|doujinshi)\b/i
const DRAWN_FOLDERS = /(^|[\/\\])(manga|manhwa|manhua|webtoons?|comics?|cómics?|historietas)([\/\\]|$)/i
const COMIC_FORMATS = new Set(['cbz', 'cbr', 'cb7', 'cbt'])

/**
 * Whether a PDF is drawn (manga, manhwa, a comic) rather than a book of text:
 * by its subjects, the folder it is in, or the other volumes of its series.
 * Only drawn ones go on to the next chapter; a book is read to its end.
 */
export function drawn(book: Book, series: BookSummary[] = []): boolean {
  return (
    book.metadata.tags.some((t) => DRAWN_WORDS.test(t)) ||
    DRAWN_FOLDERS.test(book.path.slice(0, book.path.length - (book.path.split(/[\/\\]/).pop()?.length ?? 0))) ||
    series.some((b) => COMIC_FORMATS.has(b.format))
  )
}

export class Chapters {
  following = $state<BookSummary | null>(null)
  preceding = $state<BookSummary | null>(null)
  /** The card shown after turning past an edge, waiting for one more turn. */
  offered = $state<'next' | 'prev' | null>(null)
  #book: Book
  #open?: (id: number) => void
  #leaving: () => void

  constructor(book: Book, open: ((id: number) => void) | undefined, leaving: () => void) {
    this.#book = book
    this.#open = open
    this.#leaving = leaving
  }

  /** Finds the books around this one; `when` can decide, from the series, not to. */
  async load(when?: (series: BookSummary[]) => boolean) {
    const series = this.#book.metadata.series
    if (!series || !this.#open) return
    try {
      const all = (await api.listBooks({ series, sort: 'series', offset: 0, limit: 2000 })).items.filter((b) => READABLE.has(b.format))
      const here = all.findIndex((b) => b.id === this.#book.id)
      if (here < 0 || (when && !when(all))) return
      this.following = all[here + 1] ?? null
      this.preceding = all[here - 1] ?? null
    } catch {
      // Without the series, the book reads as before.
    }
  }

  open(which: 'next' | 'prev') {
    const book = which === 'next' ? this.following : this.preceding
    if (!book || !this.#open) return
    this.#leaving()
    this.#open(book.id)
  }

  /** A turn that could not move: past the last page, or before the first. */
  pastEdge(which: 'next' | 'prev'): boolean {
    if (!(which === 'next' ? this.following : this.preceding)) return false
    if (this.offered === which) this.open(which)
    else this.offered = which
    return true
  }

  /** Back inside the book: the waiting card goes. */
  moved() {
    this.offered = null
  }
}
