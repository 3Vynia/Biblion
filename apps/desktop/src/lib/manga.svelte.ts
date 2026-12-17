import { api, errorMessage } from './api'
import type { MangaEngine } from './types'

/**
 * Manga from the extensions made for Mihon, through the Suwayomi engine.
 * Off until turned on; the engine is downloaded only when asked, and runs
 * only while it is used.
 */
class Manga {
  enabled = $state(false)
  engine = $state<MangaEngine | null>(null)
  error = $state<string | null>(null)
  #loaded = false

  async load() {
    if (this.#loaded) return
    this.#loaded = true
    ;[this.enabled, this.engine] = await Promise.all([api.getOnlineManga(), api.mangaEngine()])
  }

  async set(on: boolean) {
    await api.setOnlineManga(on)
    this.enabled = on
    if (!on) this.engine = await api.mangaEngine()
  }

  async refresh() {
    this.engine = await api.mangaEngine()
  }

  async start() {
    this.error = null
    if (this.engine) this.engine = { ...this.engine, run: 'starting' }
    try {
      this.engine = await api.startMangaEngine()
    } catch (e) {
      this.error = errorMessage(e)
      this.engine = await api.mangaEngine()
    }
  }

  async stop() {
    this.engine = await api.stopMangaEngine()
  }

  async remove() {
    this.engine = await api.removeMangaEngine()
  }
}

export const manga = new Manga()
