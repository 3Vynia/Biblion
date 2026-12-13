// Installed dictionaries, and the ones FreeDict offers. The list is asked for
// only when the user wants to see it, and nothing is asked until it is turned
// on (off by default).

import { api, errorMessage, isCancelled } from './api'
import { i18n } from './i18n.svelte'
import type { DictionaryInfo, DictionaryOffer } from './types'

/** "eng" → "en" when there is a short code, to compare with the app's. */
export const shortCode = (code: string) => {
  try {
    return new Intl.Locale(code).language
  } catch {
    return code
  }
}

/** What is installed of an offer: nothing, the same edition or an older one. */
export function offerState(offer: DictionaryOffer, installed: DictionaryInfo[]): 'none' | 'installed' | 'older' {
  const prefix = `freedict-${offer.id}-`
  const found = installed.filter((d) => d.id.startsWith(prefix))
  if (!found.length) return 'none'
  return found.some((d) => d.id.slice(prefix.length).split('/')[0].replace(/\.stardict$/, '') === offer.edition) ? 'installed' : 'older'
}

class Dictionaries {
  installed = $state<DictionaryInfo[]>([])
  enabled = $state(false)
  offers = $state<DictionaryOffer[]>([])
  loading = $state(false)
  error = $state<string | null>(null)
  /** The one being downloaded: one at a time. */
  download = $state<{ id: string; done: number; total: number; stopping: boolean } | null>(null)
  from = $state('')
  to = $state('')

  load() {
    api.listDictionaries().then((d) => (this.installed = d)).catch(() => {})
    api.getOnlineDictionaries().then((on) => (this.enabled = on)).catch(() => {})
  }

  async set(on: boolean) {
    await api.setOnlineDictionaries(on)
    this.enabled = on
    if (!on) {
      this.offers = []
      this.error = null
      if (this.download) this.stop()
    }
  }

  async see() {
    this.loading = true
    this.error = null
    try {
      const offers = await api.dictionaryOffers()
      if (!this.enabled) return
      // To the reader's own language is what most people look for.
      if (!this.from && !this.to) this.to = offers.find((o) => shortCode(o.to) === i18n.language)?.to ?? ''
      this.offers = offers
    } catch (e) {
      this.error = errorMessage(e)
    } finally {
      this.loading = false
    }
  }

  async get(offer: DictionaryOffer) {
    if (this.download) return
    this.error = null
    this.download = { id: offer.id, done: 0, total: offer.size, stopping: false }
    try {
      this.installed = await api.downloadDictionary(offer.id, (done) => this.download && (this.download.done = done))
    } catch (e) {
      if (!isCancelled(e)) this.error = errorMessage(e)
    } finally {
      this.download = null
    }
  }

  stop() {
    if (!this.download) return
    this.download.stopping = true
    api.cancelDictionary().catch(() => {})
  }
}

export const dictionaries = new Dictionaries()
