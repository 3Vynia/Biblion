// Plays the user's music. Biblion reads the files itself and gives them in
// pieces, which are put one after another without a gap; a song begins while
// the one before goes away.

import { toBuffer } from './player'

export interface Song {
  index: number
  url: string
}

/** Some seconds of a track: how fast, thousandths it lasts, whether it ends, and the samples in two channels. */
export type LoadPiece = (track: number, from: number, seconds: number) => Promise<ArrayBuffer>

/** Seconds two songs are heard together. */
export const MIX = 4
const PIECE = 12
/** Seconds always ready. */
const READY = 10

interface Events {
  /** A song is about to end (or cannot be played). */
  ended: (failed: boolean) => void
}

/** One song, playing or going away. */
class Deck {
  gain: GainNode
  lasts = 0
  #ctx: AudioContext
  #load: LoadPiece
  #events: Events
  #sources = new Set<AudioBufferSourceNode>()
  #timers = new Set<ReturnType<typeof setTimeout>>()
  /** The moment of the song where the clock was `#since`. */
  #offset: number
  #since = 0
  #read: number
  #next = 0
  #stopped = false
  /** For what Biblion cannot read and the web view perhaps can. */
  #el: HTMLAudioElement | null = null

  constructor(
    ctx: AudioContext,
    out: AudioNode,
    load: LoadPiece,
    readonly song: Song,
    from: number,
    events: Events,
  ) {
    this.#ctx = ctx
    this.#load = load
    this.#events = events
    this.#offset = this.#read = from
    this.gain = ctx.createGain()
    this.gain.gain.value = 0.0001
    this.gain.connect(out)
    void this.#more()
  }

  #later(seconds: number, fn: () => void) {
    const id = setTimeout(
      () => {
        this.#timers.delete(id)
        fn()
      },
      Math.max(0, seconds * 1000),
    )
    this.#timers.add(id)
  }

  async #more() {
    let data: ArrayBuffer
    try {
      data = await this.#load(this.song.index, this.#read, PIECE)
    } catch (e) {
      if (this.#stopped) return
      console.warn('the web view will try to play this track', e)
      if (this.#since) this.#events.ended(false)
      else this.#useElement()
      return
    }
    if (this.#stopped) return
    const [rate, lasts, ended] = new Uint32Array(data, 0, 3)
    const buffer = toBuffer(this.#ctx, new Int16Array(data, 12), 2, rate)
    this.lasts = lasts / 1000
    if (!this.#since) this.#since = this.#next = this.#ctx.currentTime + 0.08
    if (buffer) {
      // It came late: go on from here.
      const at = Math.max(this.#next, this.#ctx.currentTime + 0.03)
      this.#since += at - this.#next
      const src = this.#ctx.createBufferSource()
      src.buffer = buffer
      src.connect(this.gain)
      src.start(at)
      src.onended = () => {
        src.disconnect()
        this.#sources.delete(src)
      }
      this.#sources.add(src)
      this.#next = at + buffer.duration
      this.#read += buffer.duration
    }
    const left = this.#next - this.#ctx.currentTime
    if (ended || !buffer) this.#later(left - MIX, () => this.#events.ended(false))
    else this.#later(left - READY, () => void this.#more())
  }

  #useElement() {
    const el = (this.#el = new Audio())
    el.crossOrigin = 'anonymous' // custom scheme: needed to hear it through Web Audio
    el.addEventListener('ended', () => this.#events.ended(false))
    el.addEventListener('error', () => !this.#stopped && this.#events.ended(true))
    el.addEventListener('loadedmetadata', () => {
      if (this.#offset) el.currentTime = this.#offset
    })
    this.#ctx.createMediaElementSource(el).connect(this.gain)
    el.src = this.song.url
    el.play().catch(() => {})
  }

  get at(): number {
    if (this.#el) return this.#el.currentTime
    return this.#offset + (this.#since ? Math.max(0, this.#ctx.currentTime - this.#since) : 0)
  }

  get length(): number {
    return this.#el?.duration || this.lasts
  }

  level(volume: number, slow: number) {
    this.gain.gain.setTargetAtTime(Math.max(0.0001, volume), this.#ctx.currentTime, slow)
  }

  leave(seconds: number) {
    if (this.#stopped) return
    this.#stopped = true
    this.#timers.forEach(clearTimeout)
    this.level(0, seconds / 4)
    setTimeout(
      () => {
        this.#sources.forEach((s) => s.stop())
        if (this.#el) {
          this.#el.pause()
          this.#el.removeAttribute('src')
        }
        this.gain.disconnect()
      },
      seconds * 1000 + 100,
    )
  }
}

export class Songs {
  #ctx: AudioContext
  #out: AudioNode
  #load: LoadPiece
  #events: Events
  #deck: Deck | null = null
  /** Where the last song was left. */
  #left: { index: number; at: number } | null = null

  constructor(ctx: AudioContext, out: AudioNode, load: LoadPiece, events: Events) {
    this.#ctx = ctx
    this.#out = out
    this.#load = load
    this.#events = events
  }

  play(song: Song, volume: number) {
    if (this.#deck?.song.index === song.index) {
      this.#deck.level(volume, 0.4)
      return
    }
    const from = this.#left?.index === song.index ? this.#left.at : 0
    this.#start(song, volume, from, this.#deck ? MIX : 0.5)
  }

  #start(song: Song, volume: number, from: number, mix: number) {
    this.#deck?.leave(mix)
    this.#left = null
    const deck: Deck = new Deck(this.#ctx, this.#out, this.#load, song, from, {
      ended: (failed) => {
        if (this.#deck !== deck) return
        // The end is let sound under what comes next.
        this.#deck = null
        setTimeout(() => deck.leave(1), failed ? 0 : MIX * 1000)
        this.#events.ended(failed)
      },
    })
    this.#deck = deck
    deck.level(volume, mix / 4)
  }

  seek(part: number, volume: number) {
    const deck = this.#deck
    if (deck?.length) this.#start(deck.song, volume, Math.max(0, Math.min(deck.length - 1, part * deck.length)), 0.3)
  }

  pause() {
    if (!this.#deck) return
    this.#left = { index: this.#deck.song.index, at: this.#deck.at }
    this.#deck.leave(1)
    this.#deck = null
  }

  /** Starts the same song again from the beginning next time. */
  forget() {
    this.#left = null
  }

  /** Seconds heard and seconds it lasts. */
  get time(): { at: number; lasts: number } {
    if (this.#deck) return { at: this.#deck.at, lasts: this.#deck.length || 0 }
    return { at: this.#left?.at ?? 0, lasts: 0 }
  }
}
