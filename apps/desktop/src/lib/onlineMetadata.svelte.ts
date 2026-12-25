// Where the details of a book may be looked for. Each is off by default and
// turned on by itself.

import { api } from './api'

class Permission {
  enabled = $state(false)
  #loaded: Promise<void> | null = null
  #get: () => Promise<boolean>
  #save: (on: boolean) => Promise<void>

  constructor(get: () => Promise<boolean>, save: (on: boolean) => Promise<void>) {
    this.#get = get
    this.#save = save
  }

  load(): Promise<void> {
    this.#loaded ??= this.#get()
      .then((on) => void (this.enabled = on))
      .catch(() => {})
    return this.#loaded
  }

  async set(on: boolean) {
    const before = this.enabled
    this.enabled = on
    try {
      await this.#save(on)
    } catch (e) {
      this.enabled = before
      throw e
    }
  }
}

/** Open Library and AniList. */
export const onlineMetadata = new Permission(api.getOnlineMetadata, api.setOnlineMetadata)
/** Wikipedia, for who an author is. */
export const onlineAuthors = new Permission(api.getOnlineAuthors, api.setOnlineAuthors)
/** The Grand Comics Database, asked only about comics. */
export const onlineComics = new Permission(api.getOnlineComics, api.setOnlineComics)
