import { api, errorMessage } from './api'
import { downloads } from './downloads.svelte'
import { folders } from './folders.svelte'
import { msg } from './i18n.svelte'
import { changes, defaults, FILTERS_QUERY, readFilters, type FilterValue } from './mangaFilters'
import type { MangaFilter } from './types'
import type { BookId, MangaChapter, MangaDetails, MangaEngine, MangaExtension, MangaFound, MangaList, MangaSource } from './types'
import { ui } from './uiSettings.svelte'

/**
 * Manga through the Suwayomi engine. Off until turned on; turning it on
 * downloads the engine, which then starts by itself when something asks it
 * and rests by itself when nothing has for a while.
 */

const EXTENSION = 'pkgName name lang isNsfw isInstalled hasUpdate iconUrl versionName'
const SOURCE = 'id name lang displayName iconUrl isNsfw supportsLatest'
const COVERS_AT_ONCE = 6
const MAX_COVERS = 400
const SEARCHES_AT_ONCE = 5

/** One series, opened: what it is and its chapters. */
export interface Opened {
  found: MangaFound
  details: MangaDetails | null
  chapters: MangaChapter[] | null
  error: string | null
  /** Chapters kept already, with their book once in the library. */
  saved: Record<string, BookId | null>
}

/** "Chapter 12", or the chapter's own name when it says more. */
export function chapterLabel(c: MangaChapter): string {
  return c.name?.trim() || (c.chapterNumber >= 0 ? `${c.chapterNumber}` : '')
}

/** One source, browsed on its own: what it shows, searches and filters. */
export interface Browse {
  source: MangaSource
  mode: 'POPULAR' | 'LATEST' | 'SEARCH'
  query: string
  filters: MangaFilter[] | null
  values: FilterValue[]
  items: MangaFound[]
  page: number
  more: boolean
  loading: boolean
  error: string | null
}

export interface Shelf {
  source: MangaSource
  state: 'loading' | 'done' | 'error'
  items: MangaFound[]
  error: string | null
}

class Manga {
  enabled = $state(false)
  engine = $state<MangaEngine | null>(null)

  lists = $state<MangaList[]>([])
  extensions = $state<MangaExtension[]>([])
  /** Extensions being added, removed or updated, by package. */
  working = $state<Record<string, true>>({})
  sources = $state<MangaSource[]>([])
  /** True once the engine has told its lists and sources. */
  known = $state(false)
  loading = $state(false)
  error = $state<string | null>(null)

  /** What was searched (empty: what is popular), and each source's answer. */
  searched = $state<string | null>(null)
  shelves = $state<Shelf[]>([])

  opened = $state<Opened | null>(null)
  browsing = $state<Browse | null>(null)
  /** Languages the search asks in; empty: every one. */
  languages = $state<string[]>([])
  #browseRound = 0

  covers = $state<Record<string, string | null>>({})
  #wanted: string[] = []
  #busy = 0
  #round = 0
  #opening = 0

  get ready() {
    return !!this.engine?.installed
  }

  /** Sources and extensions for adults stay out unless asked for. */
  get shownSources() {
    return this.sources.filter((s) => ui.value.mangaAdult || !s.isNsfw)
  }

  get shownExtensions() {
    return this.extensions.filter((e) => ui.value.mangaAdult || !e.isNsfw)
  }

  /** Whether manga is on, without waking or downloading anything. */
  async peek() {
    this.enabled = await api.getOnlineManga()
  }

  async load() {
    ;[this.enabled, this.engine] = await Promise.all([api.getOnlineManga(), api.mangaEngine()])
    if (this.enabled) this.#ensureEngine()
  }

  async set(on: boolean) {
    await api.setOnlineManga(on)
    this.enabled = on
    this.engine = await api.mangaEngine()
    if (on) this.#ensureEngine()
  }

  /** The engine is downloaded as soon as manga is on, without asking again. */
  #ensureEngine() {
    const e = this.engine
    if (!e || !e.offered || e.installed) return
    if (downloads.items.some((d) => d.kind === 'suwayomi' && d.state !== 'done' && d.state !== 'failed')) return
    void downloads.add('suwayomi', 'engine', msg('Manga engine'), e.size)
  }

  retryEngine() {
    const stuck = downloads.items.find((d) => d.kind === 'suwayomi' && (d.state === 'failed' || d.state === 'paused'))
    if (stuck) downloads.resume(stuck)
    else this.#ensureEngine()
  }

  async refresh() {
    this.engine = await api.mangaEngine()
  }

  async remove() {
    this.engine = await api.removeMangaEngine()
    this.known = false
    this.lists = []
    this.extensions = []
    this.sources = []
    this.shelves = []
  }

  #ask<T>(query: string, variables?: Record<string, unknown>) {
    return api.mangaQuery<T>(query, variables)
  }

  /** Lists, extensions and sources, asked fresh from the lists' sites. */
  async know() {
    if (this.loading) return
    this.loading = true
    this.error = null
    try {
      const d = await this.#ask<{ fetchExtensions: { extensions: MangaExtension[]; extensionStores: MangaList[] } }>(
        `mutation { fetchExtensions(input: {}) { extensions { ${EXTENSION} } extensionStores { name indexUrl } } }`,
      )
      this.extensions = d.fetchExtensions.extensions
      this.lists = d.fetchExtensions.extensionStores
      await this.#loadSources()
      this.known = true
    } catch (e) {
      this.error = errorMessage(e)
    } finally {
      this.loading = false
    }
  }

  async #loadSources() {
    const d = await this.#ask<{ sources: { nodes: MangaSource[] } }>(`{ sources { nodes { ${SOURCE} } } }`)
    this.sources = d.sources.nodes.filter((s) => s.id !== '0')
  }

  async addList(address: string) {
    await this.#ask(`mutation ($u: String!) { addExtensionStore(input: { indexUrl: $u }) { extensionStore { name indexUrl } } }`, { u: address.trim() })
    this.known = false
    await this.know()
  }

  async removeList(address: string) {
    await this.#ask(`mutation ($u: String!) { removeExtensionStore(input: { indexUrl: $u }) { clientMutationId } }`, { u: address })
    this.known = false
    await this.know()
  }

  /** Adds, removes or updates an extension. */
  async change(ext: MangaExtension, how: 'install' | 'uninstall' | 'update') {
    this.working = { ...this.working, [ext.pkgName]: true }
    try {
      const d = await this.#ask<{ updateExtension: { extension: MangaExtension | null } }>(
        `mutation ($id: String!) { updateExtension(input: { id: $id, patch: { ${how}: true } }) { extension { ${EXTENSION} } } }`,
        { id: ext.pkgName },
      )
      const now = d.updateExtension.extension ?? { ...ext, isInstalled: false, hasUpdate: false }
      this.extensions = this.extensions.map((e) => (e.pkgName === ext.pkgName ? now : e))
      await this.#loadSources()
      this.shelves = []
      this.searched = null
    } finally {
      const { [ext.pkgName]: _, ...rest } = this.working
      this.working = rest
    }
  }

  /** Opens one source: its popular list first, and its own filters. */
  async browse(source: MangaSource) {
    this.opened = null
    this.browsing = { source, mode: 'POPULAR', query: '', filters: null, values: [], items: [], page: 0, more: true, loading: false, error: null }
    void this.#ask<{ source: { filters: Parameters<typeof readFilters>[0] } }>(FILTERS_QUERY, { id: source.id })
      .then((d) => {
        if (this.browsing?.source.id !== source.id) return
        const filters = readFilters(d.source.filters)
        this.browsing = { ...this.browsing, filters, values: defaults(filters) }
      })
      .catch(() => {
        if (this.browsing?.source.id === source.id) this.browsing = { ...this.browsing, filters: [] }
      })
    await this.page(true)
  }

  stopBrowsing() {
    this.#browseRound++
    this.browsing = null
  }

  /** What the source shows now: popular, latest, or a search with filters. */
  show(mode: Browse['mode'], query = '', values?: FilterValue[]) {
    const b = this.browsing
    if (!b) return
    this.browsing = { ...b, mode, query, values: values ?? b.values, items: [], page: 0, more: true, error: null }
    void this.page(true)
  }

  /** The next page (or the first, again). */
  async page(fresh = false) {
    const b = this.browsing
    if (!b || (!fresh && (b.loading || !b.more))) return
    const round = fresh ? ++this.#browseRound : this.#browseRound
    const page = fresh ? 1 : b.page + 1
    this.browsing = { ...b, loading: true, error: null }
    const filters = b.mode === 'SEARCH' && b.filters ? changes(b.filters, b.values) : []
    try {
      const d = await this.#ask<{ fetchSourceManga: { mangas: MangaFound[]; hasNextPage: boolean } }>(
        `mutation ($s: LongString!, $t: FetchSourceMangaType!, $p: Int!, $q: String, $f: [FilterChangeInput!]) { fetchSourceManga(input: { source: $s, type: $t, page: $p, query: $q, filters: $f }) { mangas { id title thumbnailUrl author } hasNextPage } }`,
        { s: b.source.id, t: b.mode, p: page, q: b.mode === 'SEARCH' && b.query ? b.query : null, f: filters.length ? filters : null },
      )
      if (round !== this.#browseRound || !this.browsing) return
      const seen = new Set(fresh ? [] : this.browsing.items.map((m) => m.id))
      const items = (fresh ? [] : this.browsing.items).concat(d.fetchSourceManga.mangas.filter((m) => !seen.has(m.id)))
      this.browsing = { ...this.browsing, items, page, more: d.fetchSourceManga.hasNextPage, loading: false }
    } catch (e) {
      if (round === this.#browseRound && this.browsing) this.browsing = { ...this.browsing, loading: false, error: errorMessage(e) }
    }
  }

  /** Asks every source at once (a few at a time); empty text: what is popular. */
  async search(text: string) {
    const round = ++this.#round
    const query = text.trim()
    this.searched = query
    const sources = this.shownSources.filter((s) => !this.languages.length || this.languages.includes(s.lang))
    this.shelves = sources.map((source) => ({ source, state: 'loading', items: [], error: null }))
    let next = 0
    const work = async () => {
      while (next < sources.length && round === this.#round) {
        const i = next++
        try {
          const d = await this.#ask<{ fetchSourceManga: { mangas: MangaFound[] } }>(
            `mutation ($s: LongString!, $t: FetchSourceMangaType!, $q: String) { fetchSourceManga(input: { source: $s, type: $t, page: 1, query: $q }) { mangas { id title thumbnailUrl author } } }`,
            { s: sources[i].id, t: query ? 'SEARCH' : 'POPULAR', q: query || null },
          )
          if (round === this.#round) this.shelves[i] = { ...this.shelves[i], state: 'done', items: d.fetchSourceManga.mangas }
        } catch (e) {
          if (round === this.#round) this.shelves[i] = { ...this.shelves[i], state: 'error', error: errorMessage(e) }
        }
      }
    }
    await Promise.all(Array.from({ length: Math.min(SEARCHES_AT_ONCE, sources.length) }, work))
  }

  /** Opens a series: its details and chapters, asked fresh from its site. */
  async open(found: MangaFound) {
    // The state keeps its own copy: a number tells which opening this is.
    const round = ++this.#opening
    const opened: Opened = { found, details: null, chapters: null, error: null, saved: {} }
    this.opened = opened
    try {
      const [d, c] = await Promise.all([
        this.#ask<{ fetchManga: { manga: MangaDetails } }>(
          `mutation ($id: Int!) { fetchManga(input: { id: $id }) { manga { id title thumbnailUrl author artist description genre status source { displayName } } } }`,
          { id: found.id },
        ),
        this.#ask<{ fetchChapters: { chapters: MangaChapter[] } }>(
          `mutation ($id: Int!) { fetchChapters(input: { mangaId: $id }) { chapters { id name chapterNumber scanlator uploadDate } } }`,
          { id: found.id },
        ),
      ])
      if (round !== this.#opening) return
      const chapters = [...c.fetchChapters.chapters].sort((a, b) => a.chapterNumber - b.chapterNumber)
      const saved = await api.mangaSaved(chapters.map((ch) => String(ch.id))).catch(() => ({}))
      if (round === this.#opening) this.opened = { ...opened, details: d.fetchManga.manga, chapters, saved }
    } catch (e) {
      if (round === this.#opening) this.opened = { ...opened, error: errorMessage(e) }
    }
  }

  close() {
    this.#opening++
    this.opened = null
  }

  /** Puts chapters in line, in order; each becomes a comic in the manga folder. */
  async download(chapters: MangaChapter[]) {
    const series = this.opened?.details?.title ?? this.opened?.found.title ?? ''
    if (!(await folders.ensure('manga'))) return
    for (const c of chapters) {
      const name = chapterLabel(c)
      await downloads.add('manga', String(c.id), series && !name.includes(series) ? `${series} · ${name}` : name, 0)
    }
  }

  wantCover(path: string) {
    if (path in this.covers || this.#wanted.includes(path)) return
    this.#wanted.push(path)
    this.#pump()
  }

  skipCover(path: string) {
    this.#wanted = this.#wanted.filter((p) => p !== path)
  }

  #pump() {
    while (this.#busy < COVERS_AT_ONCE && this.#wanted.length) {
      const path = this.#wanted.shift()!
      if (path in this.covers) continue
      this.covers[path] = null // asked: never twice, even if it fails
      this.#busy++
      api
        .mangaImage(path)
        .then((bytes) => {
          if (!bytes.byteLength) return
          this.covers[path] = URL.createObjectURL(new Blob([bytes]))
          const kept = Object.keys(this.covers)
          if (kept.length > MAX_COVERS) {
            const old = this.covers[kept[0]]
            if (old) URL.revokeObjectURL(old)
            delete this.covers[kept[0]]
          }
        })
        .catch(() => {})
        .finally(() => {
          this.#busy--
          this.#pump()
        })
    }
  }
}

export const manga = new Manga()
