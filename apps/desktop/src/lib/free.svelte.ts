// Free books from Project Gutenberg and LibriVox: which sources are on (none
// at first), the search of each, and the downloads. Kept outside the screens
// so leaving them loses nothing and stops nothing.

import { i18n, msg } from './i18n.svelte'
import { api, errorMessage } from './api'
import { downloads } from './downloads.svelte'
import type { FreeBook, FreeQuery, FreeSource, FreeTopic } from './types'

export interface SourceInfo {
  id: FreeSource
  name: string
  /** The name of its screen. */
  title: string
  what: string
  /** Who is contacted, and with what. */
  sends: string
  one: string
  /** Authors with plenty there, to begin with. */
  authors: string[]
}

export const SOURCES: SourceInfo[] = [
  {
    id: 'gutenberg',
    name: 'Project Gutenberg',
    title: msg('Free books'),
    what: msg('Classic books, as EPUB.'),
    sends: msg('Your searches and downloads go to gutenberg.org, with the name and web page of Biblion, which the site asks for.'),
    one: 'book',
    authors: ['Cervantes', 'Galdós', 'Jane Austen', 'Jules Verne', 'Edgar Allan Poe', 'Dickens'],
  },
  {
    id: 'librivox',
    name: 'LibriVox',
    title: msg('Free audiobooks'),
    what: msg('Classics read aloud by volunteers, as audiobooks.'),
    sends: msg('Your searches and downloads go to archive.org, where LibriVox keeps its recordings.'),
    one: 'audiobook',
    authors: ['Cervantes', 'Bécquer', 'Conan Doyle', 'Mark Twain', 'H. G. Wells', 'Jane Austen'],
  },
]

export const TOPICS: { id: FreeTopic; label: string }[] = [
  { id: 'adventure', label: msg('Adventure') },
  { id: 'mystery', label: msg('Mystery') },
  { id: 'horror', label: msg('Horror') },
  { id: 'scifi', label: msg('Science fiction') },
  { id: 'fantasy', label: msg('Fantasy') },
  { id: 'romance', label: msg('Love') },
  { id: 'humor', label: msg('Humour') },
  { id: 'stories', label: msg('Short stories') },
  { id: 'children', label: msg('For children') },
  { id: 'poetry', label: msg('Poetry') },
  { id: 'drama', label: msg('Theatre') },
  { id: 'history', label: msg('History') },
  { id: 'philosophy', label: msg('Philosophy') },
]

/** Lists kept, so going back to one asks for nothing. */
const MAX_LISTS = 40

/** Covers kept in memory, and asked for at the same time. */
const MAX_COVERS = 400
const COVERS_AT_ONCE = 2

const keyOf = (source: FreeSource, id: string) => `${source}:${id}`

/** What is being looked for in one source. */
class FreeSearch {
  readonly source: FreeSource
  text = $state('')
  /** Any, until the first list: then the language of Biblion. */
  language = $state('')
  topic = $state<FreeTopic | null>(null)
  sort = $state<FreeQuery['sort']>('popular')

  items = $state<FreeBook[]>([])
  more = $state(false)
  searching = $state(false)
  error = $state<string | null>(null)
  /** What the list is for: null before the first search. */
  shown = $state<Omit<FreeQuery, 'page'> | null>(null)

  #page = 0
  #generation = 0
  #lists = new Map<string, { items: FreeBook[]; more: boolean }>()

  constructor(source: FreeSource) {
    this.source = source
  }

  /** The first look: the most popular, in the language of Biblion. */
  begin() {
    if (this.shown || this.searching) return
    if (i18n.language !== 'en') this.language = i18n.language
    void this.search()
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
    const query = next ? this.shown! : { text: this.text.trim(), language: this.language, topic: this.topic, sort: this.sort }
    const page = next ? this.#page + 1 : 0
    const key = JSON.stringify([query, page])
    this.searching = true
    this.error = null
    try {
      const found = this.#lists.get(key) ?? (await api.freeSearch(this.source, { ...query, page }))
      this.#lists.delete(key)
      this.#lists.set(key, found)
      if (this.#lists.size > MAX_LISTS) this.#lists.delete(this.#lists.keys().next().value!)
      if (gen !== this.#generation) return
      const known = new Set(next ? this.items.map((b) => b.id) : [])
      const fresh = found.items.filter((b) => !known.has(b.id) && known.add(b.id))
      this.items = next ? [...this.items, ...fresh] : fresh
      this.more = found.more
      this.#page = page
      this.shown = query
    } catch (e) {
      if (gen === this.#generation) this.error = errorMessage(e)
    } finally {
      if (gen === this.#generation) this.searching = false
    }
  }
}

class FreeBooks {
  on = $state<FreeSource[]>([])
  readonly searches: Record<FreeSource, FreeSearch> = { gutenberg: new FreeSearch('gutenberg'), librivox: new FreeSearch('librivox') }

  /** Object URLs of the covers seen so far; null for books without one. */
  covers = $state<Record<string, string | null>>({})
  #wanted = new Map<string, { source: FreeSource; id: string }>()
  #loading = 0

  #loaded: Promise<void> | null = null

  load(): Promise<void> {
    this.#loaded ??= api
      .getFreeSources()
      .then((on) => void (this.on = on))
      .catch(() => {})
    return this.#loaded
  }

  async turn(source: FreeSource, on: boolean) {
    this.on = await api.setFreeSource(source, on)
    if (!on) this.searches[source].clear()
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

  start(source: FreeSource, book: { id: string; title: string; size: number }) {
    return downloads.add(source, book.id, book.title, book.size)
  }
}

export const free = new FreeBooks()
