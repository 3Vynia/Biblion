// The sections gathered in the menu's groups: their names, icons and where
// they lead. The menu, the tabs and the pinned entries all read them here.

import type { IconName } from '../components/Icon.svelte'
import { catalogs } from './catalogs.svelte'
import { free } from './free.svelte'
import { contextMenu } from './contextMenu.svelte'
import { msg, tr } from './i18n.svelte'
import { library } from './library.svelte'
import { manga } from './manga.svelte'
import { allBooks, audiobooks, favorites, finished, HUBS, hubOf, nav, readingNow, sectionOf, shelfRoute, type Hub, type Route, type Section } from './nav.svelte'
import { ui } from './uiSettings.svelte'

export interface SectionInfo {
  label: string
  icon: IconName
  route: () => Route | null
  count?: () => number | null | undefined
  /** Services that work online: whether the user turned them on. */
  on?: () => boolean
}

export type TabSection = (typeof HUBS)[Hub][number]

export const SECTIONS: Record<Section, SectionInfo> & Record<TabSection, SectionInfo> = {
  home: { label: msg('Home'), icon: 'home', route: () => ({ name: 'home' }) },
  all: { label: msg('Books'), icon: 'books', route: allBooks, count: () => library.stats && library.books },
  audiobooks: { label: msg('Audiobooks'), icon: 'headphones', route: audiobooks, count: () => library.audiobooks || null },
  authors: { label: msg('Authors'), icon: 'user', route: () => ({ name: 'authors' }), count: () => library.stats?.authors },
  series: { label: msg('Series'), icon: 'layers', route: () => ({ name: 'series' }), count: () => library.stats?.series },
  subjects: { label: msg('Subjects'), icon: 'tag', route: () => ({ name: 'subjects' }) },
  formats: { label: msg('Formats'), icon: 'file', route: () => ({ name: 'formats' }) },
  reading: { label: msg('Reading now'), icon: 'reading', route: readingNow, count: () => library.counts.reading },
  'to-read': {
    label: msg('To read'),
    icon: 'bookmark',
    route: () => (library.toRead ? shelfRoute(library.toRead.id, msg('To read'), 'to-read') : null),
    count: () => library.toRead?.book_count,
  },
  favorites: { label: msg('Favourites'), icon: 'heart', route: favorites, count: () => library.counts.favorites },
  finished: { label: msg('Finished'), icon: 'check', route: finished, count: () => library.counts.finished },
  free: { label: msg('Free books'), icon: 'sparkle', route: () => ({ name: 'free' }), on: () => free.on.includes('gutenberg') },
  'free-audio': { label: msg('Free audiobooks'), icon: 'headphones', route: () => ({ name: 'free-audio' }), on: () => free.on.includes('librivox') },
  catalogs: { label: msg('Catalogs'), icon: 'globe', route: () => ({ name: 'catalogs' }), on: () => catalogs.enabled },
  manga: { label: msg('Manga'), icon: 'panels', route: () => ({ name: 'manga' }), on: () => manga.enabled },
  downloads: { label: msg('Downloads'), icon: 'save', route: () => ({ name: 'downloads' }) },
  collections: { label: msg('Collections'), icon: 'collection', route: () => ({ name: 'collections' }), count: () => library.custom.length || null },
  notes: { label: msg('Notes'), icon: 'quote', route: () => ({ name: 'notes' }), count: () => library.counts.highlights + library.counts.bookmarks || null },
  stats: { label: msg('Stats'), icon: 'chart', route: () => ({ name: 'stats' }) },
  health: { label: msg('Library health'), icon: 'pulse', route: () => ({ name: 'health' }) },
  settings: { label: msg('Settings'), icon: 'settings', route: () => ({ name: 'settings' }) },
}

export function togglePin(section: Section) {
  const pinned = ui.value.pinned
  ui.update({ pinned: pinned.includes(section) ? pinned.filter((s) => s !== section) : [...pinned, section] })
}

/** The right button on a section: open it, or keep it in the menu. */
export function sectionMenu(e: MouseEvent, section: Section) {
  const name = tr(SECTIONS[section].label)
  contextMenu.open(e, name, [
    { label: tr('Open'), icon: SECTIONS[section].icon, run: () => openSection(section) },
    { label: ui.value.pinned.includes(section) ? tr('Unpin from the menu') : tr('Pin to the menu'), icon: 'pin', run: () => togglePin(section) },
  ])
}

export function openSection(section: Section) {
  const route = SECTIONS[section].route()
  if (route) nav.jump(route)
}

/** The tab each group was left on. */
const last: Partial<Record<Hub, Section>> = {}
export const remember = (hub: Hub, section: Section) => void (last[hub] = section)

/** Which services are on: only local settings are read, nothing goes online. */
let services: Promise<unknown> | null = null
export const loadServices = () => (services ??= Promise.all([free.load(), catalogs.load(), manga.peek().catch(() => {})]))

/** Opens a group where it was left; pressed again from inside, its first tab. */
export async function openHub(hub: Hub) {
  const inside = !nav.searching && hubOf(sectionOf(nav.route)) === hub
  if (hub === 'discover') await loadServices()
  const first = hub === 'discover' ? (HUBS.discover.find((s) => SECTIONS[s].on?.()) ?? 'free') : HUBS[hub][0]
  openSection((!inside && last[hub]) || first)
}
