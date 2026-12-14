// The files of the voices: whether they are here, their download, and a
// short sample of each one.

import { api, errorMessage, isCancelled } from '../api'
import { i18n, tr } from '../i18n.svelte'
import type { VoiceStatus } from '../types'
import { ui } from '../uiSettings.svelte'
import { narrator } from './narrator.svelte'
import { STYLES, voiceLanguage } from './settings'
import { samples, VoiceOutput } from './sound'

class Voices {
  status = $state<VoiceStatus | null>(null)
  /** Downloading them is allowed, in Privacy & online. */
  enabled = $state(false)
  downloading = $state(false)
  stopping = $state(false)
  error = $state<string | null>(null)
  /** A sample is being made or played. */
  sampling = $state(false)
  #output: VoiceOutput | null = null
  #run = 0

  async load(): Promise<VoiceStatus | null> {
    api.getOnlineVoices().then((on) => (this.enabled = on)).catch(() => {})
    try {
      if (!this.downloading) this.status = await api.voiceStatus()
    } catch (e) {
      this.error = errorMessage(e)
    }
    return this.status
  }

  async set(on: boolean) {
    await api.setOnlineVoices(on)
    this.enabled = on
    if (!on && this.downloading) this.stopping = true
  }

  async download() {
    if (this.downloading) return
    this.error = null
    this.stopping = false
    this.downloading = true
    try {
      this.status = await api.downloadVoice((done) => this.status && (this.status = { ...this.status, done }))
    } catch (e) {
      if (!isCancelled(e)) this.error = errorMessage(e)
    } finally {
      this.downloading = false
    }
    await this.load()
  }

  /** What came is kept, and the download goes on from there. */
  stopDownload() {
    this.stopping = true
    api.cancelVoiceDownload().catch(() => {})
  }

  async remove() {
    this.stopSample()
    this.error = null
    try {
      this.status = await api.removeVoice()
    } catch (e) {
      this.error = errorMessage(e)
    }
  }

  /** Says a sentence with the voice and style chosen now. */
  async sample() {
    this.stopSample()
    const run = ++this.#run
    this.sampling = true
    this.error = null
    const s = ui.value.voice
    try {
      const output = (this.#output = new VoiceOutput())
      output.style(s.style)
      await output.wake()
      const lang = voiceLanguage(i18n.locale) ?? 'en'
      const text = tr('It was late, and the library was empty. Someone had left a book open on the table.')
      const pcm = await api.voiceSay({ text, lang, voice: s.voices[s.style], steps: 8, speed: s.speed * STYLES[s.style].speed })
      if (run !== this.#run) return
      output.play(samples(pcm), 0, () => run === this.#run && this.stopSample())
    } catch (e) {
      if (run !== this.#run) return
      if (!isCancelled(e)) this.error = errorMessage(e)
      this.stopSample()
    }
  }

  stopSample() {
    if (this.sampling) this.#run++
    if (this.sampling) narrator.restLater()
    this.sampling = false
    this.#output?.close()
    this.#output = null
  }
}

export const voices = new Voices()
