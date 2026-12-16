// Reads the open book aloud. Sentences come from its reader, become sound in
// the backend, and play one after another while the next ones are made.

import { api, errorMessage, isCancelled } from '../api'
import { ambience } from '../ambience/store.svelte'
import { player } from '../listen/player.svelte'
import type { VoiceStatus } from '../types'
import { readingLog } from '../readingLog'
import { ui } from '../uiSettings.svelte'
import { speakerFor } from './catalog'
import { STYLES, voiceOf, type VoiceSettings } from './settings'
import { samples, VoiceOutput, type Sound } from './sound'
import { piecesOf, quickStart, type ChapterText, type Sentence } from './text'

/** What a reader does for the narrator. */
export interface Reading {
  title: string
  authors: string[]
  /** Language of the text, one that the voices speak. */
  lang: string
  /** The chapter on screen, and where its page starts. */
  here(): { chapter: ChapterText; start: Range | null } | null
  /** Opens the next chapter; null at the end of the book. */
  nextChapter(): Promise<ChapterText | null>
  /** Marks what is being read and turns the page to it; null when it stops. */
  show(sentence: Range | null, piece?: Range): void
}

interface Piece {
  sentence: Sentence
  text: string
  from: number
  to: number
  /** It ends the sentence. */
  end: boolean
  /** Someone is waiting for it: made the quick way. */
  quick?: boolean
}

/** Pieces made ahead of the one playing. */
const AHEAD = 4
/** Sound kept, to go back without waiting. */
const KEEP = 12
const SENTENCE_PAUSE = 0.16
/** Memory of the model is given back after this long in silence. */
const REST_MS = 60_000
const STEPS = { fast: 5, high: 8 }

class Narrator {
  status = $state<'off' | 'playing' | 'paused'>('off')
  /** The voice is not ready yet. */
  waiting = $state(false)
  sentence = $state('')
  error = $state<string | null>(null)
  reading = $state.raw<Reading | null>(null)

  /** The voices that are here; kept by their store. */
  installed: VoiceStatus[] = []

  #chapter: ChapterText | null = null
  #pieces: Piece[] = []
  #at = 0
  #sound = new Map<string, Promise<Sound>>()
  /** What the backend is making now, if anything. */
  #making: string | null = null
  #output: VoiceOutput | null = null
  /** Changes with every jump, so that old work is dropped. */
  #run = 0
  #rest: ReturnType<typeof setTimeout> | undefined
  /** This computer could not keep up with the good quality. */
  #slow = false
  #late = 0

  get active() {
    return this.status !== 'off'
  }

  get #settings(): VoiceSettings {
    return ui.value.voice
  }

  /** Reads from the page on screen, or from a place in it. */
  async start(reading: Reading, at?: Range) {
    const here = reading.here()
    if (!here) return
    this.reading = reading
    this.error = null
    this.#chapter = here.chapter
    const first = here.chapter.from(at ?? here.start)
    player.pause()
    this.#setPlaying()
    this.#announce()
    await this.#go(first)
  }

  stop() {
    if (!this.active) return
    this.#run++
    this.#output?.close()
    this.#output = null
    this.#sound.clear()
    this.#pieces = []
    this.#chapter = null
    this.reading?.show(null)
    this.reading = null
    this.status = 'off'
    this.waiting = false
    this.sentence = ''
    ambience.duck(false)
    this.#cancel()
    this.restLater()
    this.#announce()
  }

  toggle() {
    if (this.status === 'playing') this.pause()
    else if (this.status === 'paused') this.resume()
  }

  pause() {
    if (this.status !== 'playing') return
    this.status = 'paused'
    this.#output?.pause()
    ambience.duck(false)
    this.restLater()
    this.#announce()
  }

  resume() {
    if (this.status !== 'paused') return
    player.pause()
    this.#setPlaying()
    this.#announce()
    void this.#output?.wake()
    void this.#make(this.#run)
  }

  #setPlaying() {
    clearTimeout(this.#rest)
    this.status = 'playing'
    ambience.duck(this.#settings.duck)
  }

  nextSentence() {
    const now = this.#pieces[this.#at]?.sentence
    if (!now || !this.#chapter) return
    this.#continue()
    void this.#go(this.#chapter.next(now.place))
  }

  previousSentence() {
    const now = this.#pieces[this.#at]?.sentence
    if (!now || !this.#chapter) return
    this.#continue()
    void this.#go(this.#chapter.previous(now.place) ?? now)
  }

  /** Reads from another place of the same book. */
  jump(at?: Range) {
    if (this.reading) void this.start(this.reading, at)
  }

  /** Only how loud it is changed: no need to say the sentence again. */
  louder() {
    this.#output?.volume(this.#settings.volume)
  }

  /** The voice, its pace or its language changed: from this sentence on. */
  changed() {
    const now = this.#pieces[this.#at]?.sentence
    ambience.duck(this.status === 'playing' && this.#settings.duck)
    if (now) void this.#go(now)
  }

  #continue() {
    if (this.status === 'paused') this.#setPlaying()
  }

  async #go(sentence: Sentence | null) {
    const run = ++this.#run
    this.#output?.stop()
    this.#output ??= new VoiceOutput()
    this.#output.style(this.#settings.style)
    this.#output.volume(this.#settings.volume)
    if (this.status === 'playing') void this.#output.wake()
    if (!sentence) sentence = await this.#turn(run)
    if (run !== this.#run) return
    if (!sentence) return this.stop()
    this.#pieces = this.#cut(sentence, true)
    this.#at = 0
    // What is half made is only worth waiting for if it comes next.
    if (this.#making && this.#making !== this.#key(this.#pieces[0])) this.#cancel()
    await this.#play(run, 0)
  }

  /** The first sentence of the next chapter that has any. */
  async #turn(run: number): Promise<Sentence | null> {
    while (run === this.#run) {
      const chapter = await this.reading?.nextChapter().catch(() => null)
      if (!chapter || run !== this.#run) return null
      this.#chapter = chapter
      const first = chapter.from(null)
      if (first) return first
    }
    return null
  }

  #cut(sentence: Sentence, quick: boolean): Piece[] {
    const { text } = sentence
    let places = piecesOf(text)
    const piece = ([from, to]: [number, number]): Piece => ({ sentence, text: text.slice(from, to), from, to, end: to === text.length })
    if (quick && !this.#sound.has(this.#key(piece(places[0])))) {
      places = quickStart(text, places)
      return places.map((p, i) => ({ ...piece(p), quick: i === 0 }))
    }
    return places.map(piece)
  }

  /** Cuts sentences until there are enough ahead (or the chapter ends). */
  #fill() {
    while (this.#chapter && this.#pieces.length <= this.#at + AHEAD) {
      const next = this.#chapter.next(this.#pieces[this.#pieces.length - 1].sentence.place)
      if (!next) return
      this.#pieces.push(...this.#cut(next, false))
    }
  }

  #say(piece: Piece) {
    const s = this.#settings
    const steps = s.quality === 'auto' ? (this.#slow || piece.quick ? STEPS.fast : STEPS.high) : STEPS[s.quality]
    const lang = this.reading?.lang ?? 'en'
    const speaker = speakerFor(lang, s.engine, this.installed)
    const engine = speaker?.engine.id ?? s.engine
    return { pack: speaker?.pack ?? '', rate: speaker?.engine.rate ?? 0, text: piece.text, ...voiceOf(s, engine, lang), steps, speed: Math.round(s.speed * STYLES[s.style].speed * 100) / 100 }
  }

  #key(piece: Piece): string {
    return JSON.stringify(Object.values(this.#say(piece)))
  }

  #speech(piece: Piece): Promise<Sound> {
    const key = this.#key(piece)
    let sound = this.#sound.get(key)
    // Used again: it goes to the end, and the oldest are forgotten.
    if (sound) this.#sound.delete(key)
    else {
      this.#making = key
      const { pack, rate, ...say } = this.#say(piece)
      sound = api.voiceSay(pack, say).then((pcm) => samples(pcm, rate))
      sound
        .catch(() => this.#sound.get(key) === sound && this.#sound.delete(key))
        .finally(() => this.#making === key && (this.#making = null))
    }
    this.#sound.set(key, sound)
    for (const old of [...this.#sound.keys()].slice(0, -KEEP)) this.#sound.delete(old)
    return sound
  }

  /** Makes the next pieces, one at a time. */
  async #make(run: number) {
    this.#fill()
    for (let i = this.#at + 1; i <= this.#at + AHEAD; i++) {
      const piece = this.#pieces[i]
      if (!piece || run !== this.#run || this.status !== 'playing') return
      try {
        await this.#speech(piece)
      } catch {
        return // it is asked for again when its turn comes
      }
    }
  }

  async #play(run: number, wait: number) {
    const piece = this.#pieces[this.#at]
    if (!piece) return
    this.sentence = piece.sentence.text
    this.reading?.show(piece.sentence.range(), piece.sentence.range(piece.from, piece.to))
    readingLog.activity()
    const asked = performance.now()
    const late = setTimeout(() => run === this.#run && (this.waiting = true), 120)
    let sound: Sound
    try {
      sound = await this.#speech(piece).catch((e) => {
        // Dropped by a jump that came before this one.
        if (isCancelled(e) && run === this.#run) return this.#speech(piece)
        throw e
      })
    } catch (e) {
      if (run !== this.#run) return
      this.stop()
      this.error = errorMessage(e)
      return
    } finally {
      clearTimeout(late)
      if (run === this.#run) this.waiting = false
    }
    if (run !== this.#run) return
    // Silences in the middle: this computer needs the quicker way.
    const took = (performance.now() - asked) / 1000
    if (this.#at > 2 && took > wait + 0.4 && ++this.#late >= 2) this.#slow = true
    this.#output?.play(sound, Math.max(0, wait - took), () => run === this.#run && void this.#ended(run, piece))
    void this.#make(run)
  }

  async #ended(run: number, piece: Piece) {
    const { rate, pauses } = STYLES[this.#settings.style]
    const pause = !piece.end ? 0 : piece.sentence.last ? this.#settings.pause : SENTENCE_PAUSE
    this.#at++
    this.#fill()
    if (this.#pieces[this.#at]) {
      // The list does not grow for ever.
      if (this.#at > 50) this.#pieces.splice(0, this.#at - 1), (this.#at = 1)
      return this.#play(run, (pause * pauses) / rate)
    }
    await this.#go(null)
  }

  #cancel() {
    if (!this.#making) return
    this.#sound.delete(this.#making)
    this.#making = null
    api.voiceCancel().catch(() => {})
  }

  /** Gives the memory of the model back, unless there is more to say soon. */
  restLater() {
    clearTimeout(this.#rest)
    this.#rest = setTimeout(() => this.status !== 'playing' && api.voiceStop().catch(() => {}), REST_MS)
  }

  /** Tells the system what is playing, for its media keys and panel. */
  #announce() {
    const session = navigator.mediaSession
    if (!session || typeof MediaMetadata === 'undefined') return
    const book = this.reading
    session.metadata = book ? new MediaMetadata({ title: book.title, artist: book.authors.join(', ') }) : null
    session.playbackState = !book ? 'none' : this.status === 'playing' ? 'playing' : 'paused'
    const keys: [MediaSessionAction, () => void][] = [
      ['play', () => this.resume()],
      ['pause', () => this.pause()],
      ['previoustrack', () => this.previousSentence()],
      ['nexttrack', () => this.nextSentence()],
      ['seekbackward', () => this.previousSentence()],
      ['seekforward', () => this.nextSentence()],
    ]
    for (const [key, run] of keys) {
      try {
        session.setActionHandler(key, book ? run : null)
      } catch {
        // Not every web view knows every key.
      }
    }
  }
}

export const narrator = new Narrator()
