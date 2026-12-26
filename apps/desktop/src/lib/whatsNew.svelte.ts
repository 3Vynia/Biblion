// After an update, once: what the new version brings, from the changelog
// that comes with it. A first start shows nothing, there is nothing "new".

import en from '../../../../CHANGELOG.md?raw'
import es from '../locales/changelog.es.md?raw'
import { version } from '../../package.json'
import { compareVersions, parseChangelog, releasesBetween, type Release } from './changelog'
import { i18n } from './i18n.svelte'
import { ui } from './uiSettings.svelte'

class WhatsNew {
  open = $state(false)
  releases = $state<Release[]>([])

  /** Called once Biblion has its settings. */
  afterStart(fresh: boolean) {
    const seen = ui.value.seenVersion
    if (fresh) return this.#seen()
    if (seen && compareVersions(version, seen) <= 0) return
    const all = parseChangelog(i18n.locale.startsWith('es') ? es : en)
    // Before this was kept, the version just installed is all there is to say.
    this.releases = seen ? releasesBetween(all, seen, version) : all.filter((r) => r.version === version)
    if (this.releases.length) this.open = true
    else this.#seen()
  }

  close() {
    this.open = false
    this.#seen()
  }

  #seen() {
    if (ui.value.seenVersion !== version) ui.update({ seenVersion: version })
  }
}

export const whatsNew = new WhatsNew()
