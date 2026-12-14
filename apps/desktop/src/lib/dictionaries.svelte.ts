// Installed dictionaries, and the ones FreeDict and Wiktionary offer. The list is asked for
// only when the user wants to see it, and nothing is asked until it is turned
// on (off by default).

import { api, errorMessage } from './api'
import { downloads } from './downloads.svelte'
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
  const prefix = offer.folder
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
    }
  }

  async see() {
    this.loading = true
    this.error = null
    try {
      const { offers, failed } = await api.dictionaryOffers()
      if (!this.enabled) return
      // One code for each language, whatever the source uses.
      this.offers = offers.map((o) => ({ ...o, from: shortCode(o.from), to: shortCode(o.to) }))
      if (failed) this.error = errorMessage(failed)
    } catch (e) {
      this.error = errorMessage(e)
    } finally {
      this.loading = false
    }
  }

  get(offer: DictionaryOffer, title: string) {
    this.error = null
    return downloads.add('dictionary', offer.id, title, offer.size)
  }
}

export const dictionaries = new Dictionaries()
downloads.onDone((d) => d.kind === 'dictionary' && dictionaries.load())
