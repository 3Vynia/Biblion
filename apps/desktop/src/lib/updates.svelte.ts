// New versions of Biblion: looking for one, and installing it from inside
// the app. Nothing is asked of GitHub until the user presses the button, or
// turned on looking at each start.

import { api, errorMessage, type UpdateFound, type UpdateHow } from './api'
import { parseChangelog, releasesBetween, type Release } from './changelog'
import { dialog } from './dialog.svelte'
import { i18n, tr } from './i18n.svelte'
import { nav } from './nav.svelte'
import { notices } from './notice.svelte'

export const RELEASES = 'https://github.com/3Vynia/Biblion/releases/latest'

type Step = 'idle' | 'checking' | 'newest' | 'found' | 'installing' | 'ready' | 'failed'

class Updates {
  /** Look at each start. */
  auto = $state(false)
  how = $state<UpdateHow>('manual')
  step = $state<Step>('idle')
  found = $state<UpdateFound | null>(null)
  /** 0…1 while downloading, null when the size is not known. */
  progress = $state<number | null>(0)
  error = $state('')
  checkedAt = $state<number | null>(null)
  /** What the new version brings: every release since the one installed. */
  brings = $derived<Release[]>(
    this.found?.changes ? releasesBetween(parseChangelog(this.found.changes), this.found.current, this.found.version) : [],
  )

  async load() {
    ;[this.auto, this.how] = await Promise.all([api.getCheckUpdates(), api.updateHow()])
  }

  async setAuto(on: boolean) {
    await api.setCheckUpdates(on)
    this.auto = on
  }

  /** `quiet` for the look at start: only a new version is told. */
  async check(quiet = false) {
    if (this.step === 'checking' || this.step === 'installing' || this.step === 'ready') return
    this.step = 'checking'
    this.error = ''
    try {
      this.found = await api.updateCheck(i18n.locale)
      this.checkedAt = Date.now()
      this.step = this.found ? 'found' : 'newest'
      if (this.found && quiet)
        notices.say(tr('Biblion {version} is ready to download', { version: this.found.version }), {
          label: tr('What’s new'),
          run: () => nav.go({ name: 'settings', panel: 'about' }),
        })
    } catch (e) {
      this.step = quiet ? 'idle' : 'failed'
      this.error = errorMessage(e)
    }
  }

  async install() {
    const found = this.found
    if (!found || this.how === 'manual') return
    const ok = await dialog.confirm({
      title: tr('Update to Biblion {version}?', { version: found.version }),
      message:
        this.how === 'password'
          ? tr('Biblion downloads the new version, checks that it really comes from Biblion and asks your system to install it, which needs your password. Your library, notes and settings stay as they are, and a backup is made first.')
          : tr('Biblion downloads the new version, checks that it really comes from Biblion, installs it and opens again. Your library, notes and settings stay as they are, and a backup is made first.'),
      confirmLabel: tr('Update'),
    })
    if (!ok) return
    this.step = 'installing'
    this.progress = 0
    this.error = ''
    try {
      await api.updateInstall((done, total) => (this.progress = total ? Math.min(1, done / total) : null))
      this.step = 'ready'
    } catch (e) {
      this.step = 'failed'
      this.error = errorMessage(e)
    }
  }

  restart() {
    void api.updateRestart()
  }
}

export const updates = new Updates()

/** At start, if the user wants it, a little after everything else. */
export function lookAtStart() {
  updates
    .load()
    .then(() => {
      if (updates.auto) setTimeout(() => void updates.check(true), 15_000)
    })
    .catch(() => {})
}
