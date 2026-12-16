// The files of the voices: whether they are here, their download, and a
// short sample of each one.

import { api, errorMessage, isCancelled } from '../api'
import { downloads } from '../downloads.svelte'
import { i18n, msg, tr } from '../i18n.svelte'
import type { VoiceStatus } from '../types'
import { ui } from '../uiSettings.svelte'
import { narrator } from './narrator.svelte'
import { engineOf, engineOfPack, speakerFor, type EngineId } from './catalog'
import { STYLES, voiceLanguage, voiceOf } from './settings'
import { samples, VoiceOutput } from './sound'

/** The same words in the languages that some voices only speak. */
const SAMPLES: Record<string, string> = {
  en: msg('It was late, and the library was empty. Someone had left a book open on the table.'),
  es: 'Era tarde y la biblioteca estaba vacía. Alguien había dejado un libro abierto sobre la mesa.',
  de: 'Es war spät, und die Bibliothek war leer. Jemand hatte ein Buch offen auf dem Tisch liegen lassen.',
  it: 'Era tardi e la biblioteca era vuota. Qualcuno aveva lasciato un libro aperto sul tavolo.',
  pt: 'Era tarde e a biblioteca estava vazia. Alguém tinha deixado um livro aberto sobre a mesa.',
}

class Voices {
  /** Every download of voices; null until it is known. */
  packs = $state<VoiceStatus[] | null>(null)
  readonly some = $derived(!!this.packs?.some((p) => p.installed))
  /** Seconds of voice made in each second here, by model, in the last sample. */
  measured = $state<Partial<Record<EngineId, number>>>({})
  /** Downloading them is allowed, in Privacy & online. */
  enabled = $state(false)
  error = $state<string | null>(null)
  /** A sample is being made or played. */
  sampling = $state(false)
  #output: VoiceOutput | null = null
  #run = 0

  async load(): Promise<VoiceStatus[]> {
    api.getOnlineVoices().then((on) => (this.enabled = on)).catch(() => {})
    try {
      this.#have(await api.voiceStatus())
    } catch (e) {
      this.error = errorMessage(e)
    }
    return this.packs ?? []
  }

  #have(packs: VoiceStatus[]) {
    this.packs = packs
    narrator.installed = packs
  }

  has(pack: string) {
    return !!this.packs?.some((p) => p.id === pack && p.installed)
  }

  ready(engine: EngineId) {
    return engineOf(engine).packs.some((p) => this.has(p.id))
  }

  async set(on: boolean) {
    await api.setOnlineVoices(on)
    this.enabled = on
  }

  download(pack: string, title: string) {
    this.error = null
    return downloads.add('voice', pack, title, this.packs?.find((p) => p.id === pack)?.size ?? 0)
  }

  async remove(pack: string) {
    this.stopSample()
    this.error = null
    try {
      this.#have(await api.removeVoice(pack))
    } catch (e) {
      this.error = errorMessage(e)
    }
  }

  /** Says a sentence with the voice and style chosen now. */
  async sample(lang: string) {
    this.stopSample()
    const run = ++this.#run
    this.sampling = true
    this.error = null
    const s = ui.value.voice
    try {
      const output = (this.#output = new VoiceOutput())
      output.style(s.style)
      output.volume(s.volume)
      await output.wake()
      const speaker = speakerFor(lang, s.engine, this.packs ?? [])
      if (!speaker) return this.stopSample()
      const { engine, pack } = speaker
      const say = { ...voiceOf(s, engine.id, lang), steps: 8, speed: s.speed * STYLES[s.style].speed }
      const text = SAMPLES[lang] ?? (lang === voiceLanguage(i18n.locale) ? tr(SAMPLES.en) : SAMPLES.en)
      const asked = performance.now()
      const sound = samples(await api.voiceSay(pack, { ...say, text }), engine.rate)
      const took = (performance.now() - asked) / 1000
      const times = sound.data.length / engine.rate / took
      // The first time also loads the model: the best one counts.
      this.measured[engine.id] = Math.max(times, this.measured[engine.id] ?? 0)
      if (run !== this.#run) return
      output.play(sound, 0, () => run === this.#run && this.stopSample())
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
downloads.onDone((d) => {
  if (d.kind !== 'voice') return
  const first = !voices.some
  void voices.load()
  // The first voices to arrive are the ones to use.
  const engine = engineOfPack(d.id)
  if (first && engine) ui.update({ voice: { ...ui.value.voice, engine: engine.id } })
})
