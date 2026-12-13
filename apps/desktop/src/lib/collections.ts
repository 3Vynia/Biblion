// Collection edits, always confirmed by the user first.

import { tr, trn } from './i18n.svelte'
import { api, errorMessage } from './api'
import { confirm, prompt } from './dialog.svelte'
import { formatCount } from './format'
import { library } from './library.svelte'
import type { Shelf } from './types'

/** Asks for a new name, then confirms. Returns the new name, or null if cancelled. */
export async function renameCollection(shelf: Shelf): Promise<string | null> {
  const name = await prompt({ title: tr('Rename collection'), label: tr('New name'), value: shelf.name, confirmLabel: tr('Continue') })
  if (!name || name === shelf.name) return null
  const ok = await confirm({
    title: tr('Rename this collection?'),
    message: tr('“{name}” will be renamed to “{next}”.', { name: shelf.name, next: name }),
    confirmLabel: tr('Rename'),
  })
  if (!ok) return null
  try {
    await api.renameShelf(shelf.id, name)
  } catch (e) {
    await confirm({ title: tr('Could not rename the collection'), message: errorMessage(e), confirmLabel: 'OK' })
    return null
  }
  await library.refresh()
  return name
}

/** Confirms, then deletes. Returns true when the collection was deleted. */
export async function deleteCollection(shelf: Shelf): Promise<boolean> {
  const books = shelf.book_count
  const ok = await confirm({
    title: tr('Delete “{name}”?', { name: shelf.name }),
    message:
      books > 0
        ? trn(books, 'The collection will be removed. Its {n} book stays in your library.', 'The collection will be removed. Its {n} books stay in your library.') + '\n' + tr("This can't be undone.")
        : tr('The collection is empty.') + ' ' + tr("This can't be undone."),
    confirmLabel: tr('Delete collection'),
    danger: true,
  })
  if (!ok) return false
  try {
    await api.deleteShelf(shelf.id)
  } catch (e) {
    await confirm({ title: tr('Could not delete the collection'), message: errorMessage(e), confirmLabel: 'OK' })
    return false
  }
  library.changed()
  return true
}

/** Confirms, then takes the books out of the collection (they stay in the library). */
export async function removeFromCollection(shelf: Shelf, books: number[]): Promise<boolean> {
  const n = books.length
  const ok = await confirm({
    title: trn(n, 'Remove {n} book from “{name}”?', 'Remove {n} books from “{name}”?', { name: shelf.name }),
    message: trn(n, 'It stays in your library; only the collection changes.', 'They stay in your library; only the collection changes.'),
    confirmLabel: tr('Remove from collection'),
    danger: true,
  })
  if (!ok) return false
  try {
    await api.removeFromShelf(shelf.id, books)
  } catch (e) {
    await confirm({ title: tr('Could not update the collection'), message: errorMessage(e), confirmLabel: 'OK' })
    return false
  }
  library.changed()
  return true
}
