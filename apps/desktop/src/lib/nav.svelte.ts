// In-app navigation: which screen is shown, with a back stack.

import { msg } from './i18n.svelte'
import type { BookQuery, Format, SortBy } from './types'

/** Filters a "books" screen applies on top of the search text. */
export type BookFilter = Pick<
  BookQuery,
  | 'author_id'
  | 'series'
  | 'tag'
  | 'language'
  | 'shelf_id'
  | 'format'
  | 'media'
  | 'favorites_only'
  | 'reading_only'
  | 'finished_only'
>

export type Route =
  | { name: 'home' }
  | { name: 'books'; title: string; subtitle?: string; filter: BookFilter; sort?: SortBy; section?: Section }
  | { name: 'authors' }
  | { name: 'series' }
  | { name: 'subjects' }
  | { name: 'notes' }
  | { name: 'stats' }
  | { name: 'collections' }
  | { name: 'formats' }
  | { name: 'health' }
  | { name: 'free' }
  | { name: 'free-audio' }
  | { name: 'catalogs' }
  | { name: 'manga' }
  | { name: 'downloads' }
  | { name: 'settings'; panel?: SettingsPanelId }

/** The panels of Settings, in the order of its index. */
export type SettingsPanelId = 'appearance' | 'library' | 'reading' | 'voice' | 'dictionaries' | 'ambience' | 'backup' | 'privacy' | 'gestures' | 'keyboard' | 'about'

export type BooksRoute = Extract<Route, { name: 'books' }>

/** Sidebar entries; `books` routes remember which entry they belong to. */
export type Section =
  | 'home'
  | 'all'
  | 'audiobooks'
  | 'reading'
  | 'favorites'
  | 'to-read'
  | 'finished'
  | 'authors'
  | 'series'
  | 'subjects'
  | 'notes'
  | 'stats'
  | 'collections'
  | 'formats'
  | 'health'
  | 'free'
  | 'free-audio'
  | 'catalogs'
  | 'manga'
  | 'downloads'
  | 'settings'

/** The entries of the menu that gather several sections, shown as its branches. */
export const HUBS = {
  library: ['all', 'audiobooks', 'collections', 'authors', 'series', 'subjects', 'formats'],
  mine: ['reading', 'to-read', 'favorites', 'finished', 'notes', 'stats'],
  discover: ['free', 'free-audio', 'catalogs', 'manga'],
} as const satisfies Record<string, readonly Section[]>

export type Hub = keyof typeof HUBS

export const hubOf = (section: Section): Hub | null =>
  (Object.keys(HUBS) as Hub[]).find((h) => (HUBS[h] as readonly Section[]).includes(section)) ?? null

/** Sections that can be pinned to the menu: the ones inside a hub. */
export const PINNABLE: readonly Section[] = Object.values(HUBS).flat()

export function sectionOf(route: Route): Section {
  switch (route.name) {
    case 'home':
      return 'home'
    case 'books':
      return route.section ?? 'all'
    default:
      return route.name
  }
}

export const allBooks = (): BooksRoute => ({ name: 'books', title: msg('Books'), filter: { media: 'books' }, section: 'all' })
export const audiobooks = (): BooksRoute => ({ name: 'books', title: msg('Audiobooks'), filter: { media: 'audiobooks' }, section: 'audiobooks' })
export const readingNow = (): BooksRoute => ({
  name: 'books',
  title: msg('Reading now'),
  filter: { reading_only: true },
  sort: 'recently_read',
  section: 'reading',
})
export const favorites = (): BooksRoute => ({ name: 'books', title: msg('Favourites'), filter: { favorites_only: true }, section: 'favorites' })
export const finished = (): BooksRoute => ({
  name: 'books',
  title: msg('Finished'),
  filter: { finished_only: true },
  sort: 'recently_read',
  section: 'finished',
})
export const shelfRoute = (id: number, name: string, section: Section = 'collections'): BooksRoute => ({
  name: 'books',
  title: name,
  subtitle: msg('Collection'),
  filter: { shelf_id: id },
  sort: 'added_desc',
  section,
})
export const authorRoute = (id: number, name: string): BooksRoute => ({
  name: 'books',
  title: name,
  subtitle: msg('Author'),
  filter: { author_id: id },
  sort: 'series',
  section: 'authors',
})
export const seriesRoute = (name: string): BooksRoute => ({
  name: 'books',
  title: name,
  subtitle: msg('Series||one'),
  filter: { series: name },
  sort: 'series',
  section: 'series',
})
export const formatRoute = (format: Format, label: string): BooksRoute => ({
  name: 'books',
  title: label,
  subtitle: msg('Format'),
  filter: { format },
  section: 'formats',
})

export const tagRoute = (tag: string): BooksRoute => ({
  name: 'books',
  title: tag,
  subtitle: msg('Subject'),
  filter: { tag },
  section: 'subjects',
})

/** Stable key so a screen re-renders (and re-animates) only when it changes. */
export const routeKey = (r: Route) => JSON.stringify(r)

/** A step of the history; `top` ones come from the menu. */
interface Step {
  route: Route
  top: boolean
}

const MAX_STEPS = 60

class Nav {
  #steps = $state.raw<Step[]>([{ route: { name: 'home' }, top: true }])
  #at = $state(0)
  /** Counts every move, even to the screen already shown, so a search can end on any click. */
  moves = $state(0)
  /** True while search results replace the current screen. */
  searching = $state(false)

  get route(): Route {
    return this.#steps[this.#at].route
  }

  /** The screen was opened from another one, and has a way back to it. */
  get canGoBack() {
    return !this.#steps[this.#at].top && this.#at > 0
  }

  /** With the mouse or the touchpad, also between sections of the menu. */
  get hasPast() {
    return this.#at > 0
  }

  get hasFuture() {
    return this.#at < this.#steps.length - 1
  }

  #push(route: Route, top: boolean) {
    this.moves++
    const now = this.#steps[this.#at]
    if (routeKey(route) === routeKey(now.route)) {
      if (top && !now.top) this.#steps = this.#steps.map((s, i) => (i === this.#at ? { route, top } : s))
      return
    }
    const steps = [...this.#steps.slice(0, this.#at + 1), { route, top }].slice(-MAX_STEPS)
    this.#steps = steps
    this.#at = steps.length - 1
  }

  go(route: Route) {
    this.#push(route, false)
  }

  /** Top-level jump from the menu: the screen it opens has no way "back". */
  jump(route: Route) {
    this.#push(route, true)
  }

  back() {
    this.moves++
    if (this.#at > 0) this.#at--
  }

  forward() {
    this.moves++
    if (this.#at < this.#steps.length - 1) this.#at++
  }
}

export const nav = new Nav()
