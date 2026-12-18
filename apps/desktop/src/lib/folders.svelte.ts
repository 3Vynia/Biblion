import { api } from './api'
import { msg } from './i18n.svelte'
import type { DownloadKind, FolderInfo, FolderService } from './types'

/** What each service is called, and how Biblion names what it brings. */
export const SERVICES: Record<FolderService, { name: string; icon: 'sparkle' | 'headphones' | 'globe' | 'panels'; layout: string }> = {
  gutenberg: { name: 'Project Gutenberg', icon: 'sparkle', layout: msg('Author › Title (number).epub') },
  librivox: { name: 'LibriVox', icon: 'headphones', layout: msg('Author › Title (number) › chapters') },
  catalog: { name: msg('Catalogs'), icon: 'globe', layout: msg('Catalog › Author › Title') },
  manga: { name: msg('Manga'), icon: 'panels', layout: msg('Series › one file for each chapter') },
}

export const isFolderService = (k: DownloadKind): k is FolderService => k in SERVICES

/**
 * Where each download service keeps what it brings. Nothing is downloaded
 * before the user chose (or accepted) a folder for its service.
 */
class Folders {
  list = $state<FolderInfo[]>([])
  /** The service asked about, while the question is open. */
  asking = $state<FolderInfo | null>(null)
  /** Bumped when a folder joins the library, so its folders are shown again. */
  rootsChanged = $state(0)
  #answer: ((ok: boolean) => void) | null = null

  async load() {
    this.list = await api.downloadFolders()
    return this.list
  }

  of(service: FolderService) {
    return this.list.find((f) => f.service === service)
  }

  async set(service: FolderService, path: string) {
    this.list = await api.setDownloadFolder(service, path)
    this.rootsChanged++
  }

  /** True once the service has a folder: asked for first when it has none. */
  async ensure(service: FolderService): Promise<boolean> {
    const info = this.of(service) ?? (await this.load()).find((f) => f.service === service)
    if (!info) return false
    if (info.folder) return true
    this.#answer?.(false)
    return new Promise((resolve) => {
      this.#answer = resolve
      this.asking = info
    })
  }

  /** Ends the question: with a folder, or without one (cancelled). */
  async answer(path: string | null) {
    const info = this.asking
    const done = this.#answer
    if (path && info) await this.set(info.service, path)
    this.asking = null
    this.#answer = null
    done?.(!!path)
  }
}

export const folders = new Folders()
