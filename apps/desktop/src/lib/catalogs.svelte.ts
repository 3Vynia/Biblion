// OPDS catalogs the user added: whether they may be opened (not at first),
// which one is being looked at, and how far into it. Kept outside the screen
// so leaving it loses nothing.

import { api, errorMessage } from './api'
import type { CatalogEntry, CatalogFeed, CatalogFile, CatalogInfo, CatalogWanted } from './types'

/** Covers kept in memory, and asked for at the same time. */
const MAX_COVERS = 300
const COVERS_AT_ONCE = 3

class Catalogs {
  enabled = $state(false)
  list = $state<CatalogInfo[]>([])
  /** The one being looked at. */
  current = $state<string | null>(null)
  /** The pages opened in it, the last one on screen. */
  trail = $state<CatalogFeed[]>([])
  loading = $state(false)
  more = $state(false)
  error = $state<string | null>(null)
  /** Object URLs of covers, by their address; null when it had none. */
  covers = $state<Record<string, string | null>>({})

  #loaded: Promise<void> | null = null
  #run = 0
  #wanted: string[] = []
  #busy = 0

  get feed(): CatalogFeed | null {
    return this.trail.at(-1) ?? null
  }

  get catalog(): CatalogInfo | null {
    return this.list.find((c) => c.id === this.current) ?? null
  }

  load(): Promise<void> {
    this.#loaded ??= Promise.all([api.getOnlineCatalogs(), api.listCatalogs()])
      .then(([on, list]) => {
        this.enabled = on
        this.list = list
      })
      .catch(() => {})
    return this.#loaded
  }

  async set(on: boolean) {
    await api.setOnlineCatalogs(on)
    this.enabled = on
    if (!on) this.close()
  }

  /** On coming to the screen: the one looked at last, or the first. */
  async visit() {
    await this.load()
    if (this.enabled && !this.current && this.list.length) await this.open(this.list[0].id)
  }

  async add(name: string, url: string, user: string, password: string) {
    const c = await api.addCatalog(name, url, user.trim() || null, password || null)
    this.list = [...this.list, c]
    await this.open(c.id)
  }

  async remove(id: string) {
    this.list = await api.removeCatalog(id)
    if (this.current === id) {
      this.close()
      if (this.list.length) void this.open(this.list[0].id)
    }
  }

  close() {
    this.#run++
    this.current = null
    this.trail = []
    this.error = null
    this.loading = false
  }

  /** The first page of a catalog. */
  async open(id: string) {
    this.close()
    this.current = id
    await this.#go('', 'new')
  }

  /** A shelf, an author, a series… */
  follow(url: string) {
    return this.#go(url, 'push')
  }

  search(template: string, words: string) {
    const url = template.replace('{searchTerms}', encodeURIComponent(words.trim())).replace(/\{[^}]*\?\}/g, '')
    return this.#go(url, 'push')
  }

  /** Back to one of the pages opened before. */
  back(to: number) {
    this.#run++
    this.loading = false
    this.error = null
    this.trail = this.trail.slice(0, to + 1)
  }

  async loadMore() {
    const feed = this.feed
    if (!feed?.next || this.more) return
    const id = this.current!
    const run = this.#run
    this.more = true
    try {
      const next = await api.catalogFeed(id, feed.next)
      if (run !== this.#run) return
      this.trail = [...this.trail.slice(0, -1), { ...feed, entries: [...feed.entries, ...next.entries], next: next.next }]
    } catch (e) {
      if (run === this.#run) this.error = errorMessage(e)
    } finally {
      if (run === this.#run) this.more = false
    }
  }

  async #go(url: string, how: 'new' | 'push') {
    const id = this.current
    if (!id) return
    const run = ++this.#run
    this.loading = true
    this.error = null
    try {
      const feed = await api.catalogFeed(id, url)
      if (run !== this.#run) return
      // A search keeps the place to search from.
      if (!feed.search) feed.search = this.feed?.search ?? null
      this.trail = how === 'new' ? [feed] : [...this.trail, feed]
    } catch (e) {
      if (run === this.#run) this.error = errorMessage(e)
    } finally {
      if (run === this.#run) this.loading = false
    }
  }

  /** What to keep in the list of downloads for one file of a book. */
  wanted(entry: CatalogEntry, file: CatalogFile): CatalogWanted {
    return { catalog: this.current!, url: file.url, format: file.format, title: entry.title || 'Untitled', author: entry.authors[0] ?? null }
  }

  wantCover(url: string) {
    if (url in this.covers || this.#wanted.includes(url)) return
    this.#wanted.push(url)
    this.#pump()
  }

  skipCover(url: string) {
    this.#wanted = this.#wanted.filter((u) => u !== url)
  }

  #pump() {
    const id = this.current
    while (id && this.#busy < COVERS_AT_ONCE && this.#wanted.length) {
      const url = this.#wanted.shift()!
      this.#busy++
      api
        .catalogCover(id, url)
        .then((bytes) => (bytes.byteLength ? URL.createObjectURL(new Blob([bytes])) : null))
        .catch(() => null)
        .then((src) => {
          const kept = Object.entries(this.covers)
          if (kept.length >= MAX_COVERS) {
            const [old, src] = kept[0]
            if (src) URL.revokeObjectURL(src)
            delete this.covers[old]
          }
          this.covers[url] = src
        })
        .finally(() => {
          this.#busy--
          this.#pump()
        })
    }
  }
}

export const catalogs = new Catalogs()
