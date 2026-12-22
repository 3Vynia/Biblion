// What can be done with one book or with many, from the menu of the right
// button and the selection bar. Whatever edits or removes asks first.

import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { api, errorMessage } from './api'
import { removeFromCollection } from './collections'
import type { MenuEntry } from './contextMenu.svelte'
import { confirm, prompt } from './dialog.svelte'
import { embedding } from './embed.svelte'
import { formatCount, isComic } from './format'
import { tr, trn } from './i18n.svelte'
import { library, TO_READ } from './library.svelte'
import { authorRoute, nav, seriesRoute } from './nav.svelte'
import { notices } from './notice.svelte'
import type { Book, BookSummary, FileTask, Shelf } from './types'

export type Job = { kind: 'edit'; ids: number[] } | { kind: 'details'; book: Book } | { kind: 'files'; task: FileTask; ids: number[] }

class BookActions {
  /** The window open over the library: editing, or working with files. */
  job = $state.raw<Job | null>(null)
  /** Books just taken out: nothing should keep showing them. */
  gone = $state.raw<ReadonlySet<number>>(new Set())

  close() {
    this.job = null
  }

  async #try(work: () => Promise<void>) {
    try {
      await work()
      return true
    } catch (e) {
      await confirm({ title: tr('That did not work'), message: errorMessage(e), confirmLabel: 'OK' })
      return false
    }
  }

  // ── Organising ──

  async addTo(ids: number[], shelf: Shelf) {
    const name = shelfName(shelf)
    if (ids.length > 1) {
      const ok = await confirm({
        title: trn(ids.length, 'Add {n} book to “{name}”?', 'Add {n} books to “{name}”?', { name }),
        message: tr('They stay where they are; a book can be in several collections.'),
        confirmLabel: tr('Add'),
      })
      if (!ok) return false
    }
    return this.#try(async () => {
      const added = await api.addToShelf(shelf.id, ids)
      library.changed()
      notices.say(added ? trn(added, '{n} book added to “{name}”', '{n} books added to “{name}”', { name }) : tr('Already in “{name}”', { name }))
    })
  }

  async addToNew(ids: number[]) {
    const name = await prompt({ title: tr('New collection'), label: tr('Collection name'), value: '', confirmLabel: tr('Create') })
    if (!name) return false
    return this.#try(async () => {
      const id = await api.createShelf(name)
      const added = await api.addToShelf(id, ids)
      library.changed()
      notices.say(trn(added, '{n} book added to “{name}”', '{n} books added to “{name}”', { name }))
    })
  }

  async takeFrom(ids: number[], shelf: Shelf) {
    return removeFromCollection({ ...shelf, name: shelfName(shelf) }, ids)
  }

  async favorite(ids: number[], on: boolean) {
    const n = ids.length
    if (!on || n > 1) {
      const ok = await confirm({
        title: on ? trn(n, 'Add {n} book to favourites?', 'Add {n} books to favourites?') : trn(n, 'Remove {n} book from favourites?', 'Remove {n} books from favourites?'),
        message: trn(n, 'It stays in your library.', 'They stay in your library.'),
        confirmLabel: on ? tr('Add') : tr('Remove'),
      })
      if (!ok) return false
    }
    return this.#try(async () => {
      const changed = await api.setFavorites(ids, on)
      library.changed()
      notices.say(on ? trn(changed, '{n} book added to favourites', '{n} books added to favourites') : trn(changed, '{n} book removed from favourites', '{n} books removed from favourites'))
    })
  }

  async finished(ids: number[], on: boolean) {
    const n = ids.length
    const ok = await confirm({
      title: on ? trn(n, 'Mark {n} book as finished?', 'Mark {n} books as finished?') : trn(n, 'Mark {n} book as not read?', 'Mark {n} books as not read?'),
      message: on
        ? tr('They count as finished today in your stats, unless they were finished before.')
        : tr('Where you were in them is forgotten, and they start from the beginning. Highlights, notes and reading time stay.'),
      confirmLabel: on ? tr('Mark as finished') : tr('Mark as not read'),
      danger: !on,
    })
    if (!ok) return false
    return this.#try(async () => {
      const changed = await api.setFinished(ids, on)
      library.changed()
      notices.say(on ? trn(changed, '{n} book marked as finished', '{n} books marked as finished') : trn(changed, '{n} book marked as not read', '{n} books marked as not read'))
    })
  }

  // ── Files ──

  async show(id: number) {
    await this.#try(async () => revealItemInDir((await api.getBook(id)).path))
  }

  async editOne(id: number) {
    await this.#try(async () => {
      this.job = { kind: 'details', book: await api.getBook(id) }
    })
  }

  async trash(ids: number[], title?: string) {
    const n = ids.length
    const ok = await confirm({
      title: title ? tr('Move “{title}” to the trash?', { title }) : trn(n, 'Move {n} book to the trash?', 'Move {n} books to the trash?'),
      message: trn(
        n,
        'The file goes to the system trash, where you can get it back. The book leaves Biblion, with its notes and progress.',
        'The files go to the system trash, where you can get them back. The books leave Biblion, with their notes and progress.',
      ),
      confirmLabel: tr('Move to the trash'),
      danger: true,
    })
    if (!ok) return false
    return this.#try(async () => {
      const report = await api.trashBooks(ids)
      const kept = new Set(report.kept)
      this.gone = new Set(ids.filter((id) => !kept.has(id)))
      library.changed()
      if (report.removed) notices.say(trn(report.removed, '{n} book moved to the trash', '{n} books moved to the trash'))
      if (report.failed.length)
        await confirm({
          title: trn(report.failed.length, '{n} file could not be moved', '{n} files could not be moved'),
          message: [
            ...report.failed.slice(0, 5).map(([p, why]) => `${p}: ${tr(why)}`),
            trn(report.failed.length, 'This book stays in Biblion, with its notes and progress.', 'These books stay in Biblion, with their notes and progress.'),
          ].join('\n\n'),
          confirmLabel: 'OK',
        })
    })
  }
}

export const bookActions = new BookActions()

const shelfName = (s: Shelf) => (s.id === library.toRead?.id ? tr(TO_READ) : s.name)

export async function openAuthor(name: string) {
  const page = await api.listAuthors(name, 0, 20)
  const match = page.items.find((a) => a.name.toLowerCase() === name.toLowerCase())
  if (match) nav.go(authorRoute(match.id, match.name))
}

/** The collections to add books to; with one book, also those it is in. */
export async function collectionEntries(ids: number[], done?: () => void): Promise<MenuEntry[]> {
  const inside = ids.length === 1 ? await api.bookShelves(ids[0]).catch(() => [] as number[]) : []
  const toRead = library.toRead
  const entry = (s: Shelf): MenuEntry => {
    const member = inside.includes(s.id)
    return {
      label: shelfName(s),
      icon: s === toRead ? 'bookmark' : 'collection',
      checked: ids.length === 1 ? member : undefined,
      run: async () => (member ? await bookActions.takeFrom(ids, s) : await bookActions.addTo(ids, s)) && done?.(),
    }
  }
  return [
    { label: tr('New collection…'), icon: 'plus', run: async () => (await bookActions.addToNew(ids)) && done?.() },
    null,
    ...(toRead ? [entry(toRead)] : []),
    ...library.custom.map(entry),
  ]
}

const files = (ids: number[], task: FileTask) => () => (bookActions.job = { kind: 'files', task, ids })

/** Everything that can be done with several books. */
export function manyEntries(ids: number[], shelf: Shelf | undefined, done: () => void): MenuEntry[] {
  const after = (work: Promise<boolean>) => work.then((ok) => ok && done())
  return [
    { label: tr('Add to collection'), icon: 'collection', more: () => collectionEntries(ids, done) },
    { label: tr('Add to favourites'), icon: 'heart', run: () => after(bookActions.favorite(ids, true)) },
    { label: tr('Remove from favourites'), icon: 'minus', run: () => after(bookActions.favorite(ids, false)) },
    { label: tr('Mark as finished'), icon: 'check', run: () => after(bookActions.finished(ids, true)) },
    { label: tr('Mark as not read'), icon: 'rewind', run: () => after(bookActions.finished(ids, false)) },
    null,
    { label: tr('Edit details…'), icon: 'edit', run: () => (bookActions.job = { kind: 'edit', ids }) },
    { label: tr('Rename files…'), icon: 'text', run: files(ids, 'rename') },
    { label: tr('Move to a folder…'), icon: 'folder', run: files(ids, 'move') },
    { label: tr('Copy to a folder or drive…'), icon: 'copy', run: files(ids, 'copy') },
    null,
    ...(shelf ? [{ label: tr('Remove from this collection'), icon: 'minus' as const, danger: true, run: () => after(bookActions.takeFrom(ids, shelf)) }] : []),
    { label: tr('Move to the trash…'), icon: 'trash', danger: true, run: () => after(bookActions.trash(ids)) },
  ]
}

interface One {
  onopen: (b: BookSummary) => void
  ondetails: (b: BookSummary) => void
  onpick?: () => void
  shelf?: Shelf
}

/** Everything that can be done with one book. */
export function oneEntries(b: BookSummary, { onopen, ondetails, onpick, shelf }: One): MenuEntry[] {
  const ids = [b.id]
  const author = b.authors[0]
  return [
    { label: b.format === 'audio' ? tr('Listen') : tr('Read'), icon: 'play', run: () => onopen(b) },
    { label: tr('Details'), icon: 'info', run: () => ondetails(b) },
    ...(onpick ? [{ label: tr('Select'), icon: 'select' as const, run: onpick }] : []),
    null,
    { label: tr('Add to collection'), icon: 'collection', more: () => collectionEntries(ids) },
    { label: b.favorite ? tr('Remove from favourites') : tr('Add to favourites'), icon: 'heart', run: () => bookActions.favorite(ids, !b.favorite) },
    { label: tr('Mark as finished'), icon: 'check', run: () => bookActions.finished(ids, true) },
    ...(b.progress !== null ? [{ label: tr('Mark as not read'), icon: 'rewind' as const, run: () => bookActions.finished(ids, false) }] : []),
    null,
    ...(author ? [{ label: tr('More by {author}', { author }), icon: 'user' as const, run: () => openAuthor(author).catch(() => {}) }] : []),
    ...(b.series ? [{ label: tr('Series: {series}', { series: b.series }), icon: 'layers' as const, run: () => nav.go(seriesRoute(b.series!)) }] : []),
    ...(author || b.series ? [null] : []),
    { label: tr('Edit details…'), icon: 'edit', run: () => bookActions.editOne(b.id) },
    {
      label: tr('File'),
      icon: 'file',
      more: () => [
        { label: tr('Show in its folder'), icon: 'folder', run: () => bookActions.show(b.id) },
        { label: tr('Rename file…'), icon: 'text', run: files(ids, 'rename') },
        { label: tr('Move to a folder…'), icon: 'folder', run: files(ids, 'move') },
        { label: tr('Copy to a folder or drive…'), icon: 'copy', run: files(ids, 'copy') },
        ...(isComic(b.format) ? [{ label: tr('Write the details into the file'), icon: 'save' as const, disabled: !!embedding.running, run: () => embedding.start(ids) }] : []),
      ],
    },
    null,
    ...(shelf ? [{ label: tr('Remove from this collection'), icon: 'minus' as const, danger: true, run: () => bookActions.takeFrom(ids, shelf) }] : []),
    { label: tr('Move to the trash…'), icon: 'trash', danger: true, run: () => bookActions.trash(ids, b.title) },
  ]
}

export const manyTitle = (n: number) => `${formatCount(n)} ${trn(n, 'book selected', 'books selected')}`
