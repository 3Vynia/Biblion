// Reader preferences shared by every reader, loaded once and saved (debounced)
// to settings.json through the backend. A book can have its own: then what
// changes while it is open changes only for it, and the rest of the books keep
// the shared ones.

import { api } from '../lib/api'
import { DEFAULT_SETTINGS, normalizeSettings, type ReaderSettings } from './readerSettings'

const SAVE_DELAY_MS = 400

type Own = Partial<ReaderSettings>

class SettingsStore {
  /** What the open book uses: the shared settings, with its own on top. */
  value = $state<ReaderSettings>({ ...DEFAULT_SETTINGS })
  /** The open book, when it has settings of its own. */
  ownBook = $state<number | null>(null)
  #shared: ReaderSettings = { ...DEFAULT_SETTINGS }
  #books: Record<string, Own> = {}
  #open: number | null = null
  #loaded: Promise<void> | null = null
  #timer: ReturnType<typeof setTimeout> | undefined

  /** Reads the settings again (after restoring a backup). */
  reload(): Promise<void> {
    this.#loaded = null
    return this.load()
  }

  load(): Promise<void> {
    this.#loaded ??= api
      .getReaderSettings()
      .then((raw) => {
        this.#shared = normalizeSettings(raw)
        const books = (raw as { books?: unknown } | null)?.books
        this.#books = books && typeof books === 'object' ? (books as Record<string, Own>) : {}
        this.#show()
      })
      .catch((e) => console.error('could not load reader settings', e))
    return this.#loaded
  }

  #show() {
    const own = this.#open !== null ? this.#books[this.#open] : undefined
    this.ownBook = own ? this.#open : null
    this.value = own ? normalizeSettings({ ...this.#shared, ...own }) : this.#shared
  }

  /** A reader opened this book (or closed it, with null). */
  openBook(id: number | null) {
    this.#open = id
    this.#show()
  }

  update(patch: Partial<ReaderSettings>) {
    const own = this.ownBook !== null ? this.#books[this.ownBook] : undefined
    if (own) Object.assign(own, patch)
    else this.#shared = normalizeSettings({ ...this.#shared, ...patch })
    this.#show()
    this.#save()
  }

  /** Gives the open book settings of its own, starting from the shared ones; or takes them away. */
  setOwn(on: boolean) {
    if (this.#open === null) return
    if (on) this.#books[this.#open] = {}
    else delete this.#books[this.#open]
    this.#show()
    this.#save()
  }

  #save() {
    clearTimeout(this.#timer)
    const snapshot = { ...$state.snapshot(this.#shared), books: $state.snapshot(this.#books) }
    this.#timer = setTimeout(() => {
      api.setReaderSettings(snapshot).catch((e) => console.error('could not save reader settings', e))
    }, SAVE_DELAY_MS)
  }

  /** Puts back the settings of one kind of book. */
  reset(keys: readonly (keyof ReaderSettings)[]) {
    this.update(Object.fromEntries(keys.map((k) => [k, DEFAULT_SETTINGS[k]])))
  }
}

export const readerSettings = new SettingsStore()
