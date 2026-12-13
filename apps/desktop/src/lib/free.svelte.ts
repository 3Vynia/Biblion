// Free books from Project Gutenberg and LibriVox: which sources are on (none
// at first), the search being looked at, and the downloads. Kept outside the
// screen so leaving it loses nothing and stops nothing.

import { msg } from './i18n.svelte'
import { api, errorMessage, isCancelled } from './api'
import { library } from './library.svelte'
import type { BookId, FreeBook, FreeSource } from './types'

export interface SourceInfo {
  id: FreeSource
  name: string
  what: string
  /** Who is contacted, and with what. */
  sends: string
  one: string
}

export const SOURCES: SourceInfo[] = [
  {
    id: 'gutenberg',
    name: 'Project Gutenberg',
    what: msg('Classic books, as EPUB.'),
    sends: msg('Your searches and downloads go to gutenberg.org, with the name and web page of Biblion, which the site asks for.'),
    one: 'book',
  },
  {
    id: 'librivox',
    name: 'LibriVox',
    what: msg('Classics read aloud by volunteers, as audiobooks.'),
    sends: msg('Your searches and downloads go to archive.org, where LibriVox keeps its recordings.'),
    one: 'audiobook',
  },
]

export interface Download {
  title: string
  /** Bytes so far, and in all (0 when unknown). */
  done: number
  total: number
  state: 'running' | 'stopping' | 'done' | 'failed'
  error?: string
  bookId?: BookId | null
}

/** Covers kept in memory, and asked for at the same time. */
const MAX_COVERS = 400
const COVERS_AT_ONCE = 2

const keyOf = (source: FreeSource, id: string) => `${source}:${id}`

class FreeBooks {
  on = $state<FreeSource[]>([])
  source = $state<FreeSource>('gutenberg')
  text = $state('')
  language = $state('')

  items = $state<FreeBook[]>([])
  more = $state(false)
  searching = $state(false)
  error = $state<string | null>(null)
  /** What the list is for: null before the first search. */
  shown = $state<{ text: string } | null>(null)

  downloads = $state<Record<string, Download>>({})
  /** Called when a book arrives, whatever screen is open. */
  onFinished: ((title: string) => void) | null = null

  /** Object URLs of the covers seen so far; null for books without one. */
  covers = $state<Record<string, string | null>>({})
  #wanted = new Map<string, { source: FreeSource; id: string }>()
  #loading = 0

  #page = 0
  #generation = 0
  #loaded: Promise<void> | null = null

  load(): Promise<void> {
    this.#loaded ??= api
      .getFreeSources()
      .then((on) => {
        this.on = on
        if (on.length && !on.includes(this.source)) this.source = on[0]
      })
      .catch(() => {})
    return this.#loaded
  }

  async turn(source: FreeSource, on: boolean) {
    this.on = await api.setFreeSource(source, on)
    if (!on && source === this.source) this.clear()
  }

  show(source: FreeSource) {
    if (source === this.source) return
    this.source = source
    this.clear()
  }

  clear() {
    this.#generation++
    this.items = []
    this.more = this.searching = false
    this.error = this.shown = null
  }

  /** Searches, or asks for the next page of the same search. */
  async search(next = false) {
    if (next && (this.searching || !this.shown)) return
    const gen = ++this.#generation
    const text = next ? this.shown!.text : this.text.trim()
    const page = next ? this.#page + 1 : 0
    this.searching = true
    this.error = null
    try {
      const found = await api.freeSearch(this.source, text, this.language, page)
      if (gen !== this.#generation) return
      const known = new Set(next ? this.items.map((b) => b.id) : [])
      const fresh = found.items.filter((b) => !known.has(b.id) && known.add(b.id))
      this.items = next ? [...this.items, ...fresh] : fresh
      this.more = found.more
      this.#page = page
      this.shown = { text }
    } catch (e) {
      if (gen === this.#generation) this.error = errorMessage(e)
    } finally {
      if (gen === this.#generation) this.searching = false
    }
  }

  cover(source: FreeSource, id: string): string | null {
    return this.covers[keyOf(source, id)] ?? null
  }

  /** Asks for a cover once, when its book comes into sight. */
  wantCover(source: FreeSource, id: string) {
    const key = keyOf(source, id)
    if (key in this.covers || this.#wanted.has(key)) return
    this.#wanted.set(key, { source, id })
    void this.#loadCovers()
  }

  /** The book left the screen: its cover is not asked for if it was waiting. */
  skipCover(source: FreeSource, id: string) {
    this.#wanted.delete(keyOf(source, id))
  }

  async #loadCovers() {
    if (this.#loading >= COVERS_AT_ONCE) return
    this.#loading++
    for (let next; (next = this.#wanted.entries().next().value); ) {
      const [key, { source, id }] = next
      this.#wanted.delete(key)
      if (key in this.covers) continue
      this.covers[key] = null // asked: never twice, even if it fails
      const bytes = await api.freeCover(source, id).catch(() => null)
      if (bytes?.byteLength) this.covers[key] = URL.createObjectURL(new Blob([bytes]))
      const keys = Object.keys(this.covers)
      if (keys.length > MAX_COVERS) this.#forget(keys[0])
    }
    this.#loading--
  }

  #forget(key: string) {
    const url = this.covers[key]
    if (url) URL.revokeObjectURL(url)
    delete this.covers[key]
  }

  download(source: FreeSource, id: string): Download | undefined {
    return this.downloads[keyOf(source, id)]
  }

  async start(source: FreeSource, book: { id: string; title: string; size: number }) {
    const key = keyOf(source, book.id)
    const now = this.downloads[key]?.state
    if (now === 'running' || now === 'stopping') return
    this.downloads[key] = { title: book.title, done: 0, total: book.size, state: 'running' }
    const d = this.downloads[key]
    try {
      d.bookId = await api.freeDownload(source, book.id, (done) => (d.done = done))
      d.state = 'done'
      library.changed()
      this.onFinished?.(book.title)
    } catch (e) {
      if (isCancelled(e)) delete this.downloads[key]
      else {
        d.state = 'failed'
        d.error = errorMessage(e)
      }
    }
  }

  async stop(source: FreeSource, id: string) {
    const d = this.download(source, id)
    if (d?.state !== 'running') return
    d.state = 'stopping'
    await api.freeCancel(source, id)
  }
}

export const free = new FreeBooks()
