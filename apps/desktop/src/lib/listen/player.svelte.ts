// Plays audiobooks. There is one player for the whole app, so a book keeps
// playing while its screen is closed and the library is browsed.

import { tr } from '../i18n.svelte'
import { api, errorMessage } from '../api'
import { library } from '../library.svelte'
import { ReadingTracker } from '../readingLog'
import type { AudioBookInfo, Book } from '../types'
import { ui } from '../uiSettings.svelte'
import { Timeline, audioLocator, placeFromLocator } from './timeline'

/** Seconds to go back and forward, as chosen in Settings. */
export const back = () => ui.value.listenBack
export const forward = () => ui.value.listenForward
export const MIN_SPEED = 0.5
export const MAX_SPEED = 3
/** Speeds offered with one click. */
export const SPEEDS = [0.8, 1, 1.15, 1.25, 1.5, 1.75, 2]
/** The sound fades over the last seconds of the sleep timer. */
const FADE_SECONDS = 12
const SAVE_EVERY_MS = 10_000
const TICK_MS = 1000
/** "Previous chapter" restarts the current one after this long. */
const RESTART_AFTER = 4

export type Sleep = { left: number } | { chapter: number } | null

class AudioPlayer {
  book = $state<Book | null>(null)
  timeline = $state.raw<Timeline | null>(null)
  status = $state<'idle' | 'loading' | 'ready' | 'error'>('idle')
  error = $state('')
  playing = $state(false)
  position = $state(0)
  sleep = $state<Sleep>(null)

  readonly chapter = $derived(this.timeline?.chapterAt(this.position) ?? null)
  readonly title = $derived(this.book?.metadata.title ?? this.book?.path.split(/[\\/]/).pop() ?? '')

  #info: AudioBookInfo | null = null
  #audio: HTMLAudioElement | null = null
  #file = -1
  /** Where to jump once the file that is loading is ready. */
  #pending: number | null = null
  #timer: ReturnType<typeof setInterval> | undefined
  #lastTick = 0
  #saved = { at: 0, position: -1 }
  // Counts even with the window hidden: listening needs no screen.
  #log = new ReadingTracker((id, day, seconds) => api.logReading(id, day, seconds, 0))

  get speed() {
    return ui.value.listenSpeed
  }

  /** Opens a book where it was left (or at a bookmark) and plays it. */
  async open(book: Book, at?: string) {
    const bookmark = placeFromLocator(at)
    if (this.book?.id === book.id && this.status === 'ready') {
      if (bookmark) this.seek(this.timeline!.position(bookmark))
      this.play()
      return
    }
    this.close()
    this.book = book
    this.status = 'loading'
    try {
      const info = await api.audioBook(book.id)
      if (this.book?.id !== book.id) return // another book was opened meanwhile
      this.#info = info
      const timeline = new Timeline(info)
      this.timeline = timeline
      const saved = bookmark ?? placeFromLocator(book.progress?.locator)
      const position = saved ? timeline.position(saved) : 0
      // A finished book starts again.
      this.position = !bookmark && position >= timeline.seconds - 1 ? 0 : position
      this.status = 'ready'
      this.#log.start(book.id)
      this.#timer = setInterval(() => this.#tick(), TICK_MS)
      this.play()
    } catch (e) {
      if (this.book?.id === book.id) this.#fail(errorMessage(e))
    }
  }

  /** Stops and forgets the book; the place is saved. */
  close() {
    if (this.status === 'ready') this.#save()
    clearInterval(this.#timer)
    this.#log.stop()
    this.playing = false
    const audio = this.#audio
    this.#audio = null
    if (audio) {
      audio.pause()
      audio.removeAttribute('src')
      audio.load()
    }
    this.#file = -1
    this.#pending = null
    this.#info = null
    this.#saved = { at: 0, position: -1 }
    this.book = this.timeline = this.sleep = null
    this.position = 0
    this.error = ''
    this.status = 'idle'
    this.#announce()
  }

  toggle() {
    if (this.playing) this.pause()
    else this.play()
  }

  play() {
    const t = this.timeline
    if (this.status !== 'ready' || !t) return
    if (this.position >= t.seconds - 0.5) this.position = 0
    this.playing = true
    this.#lastTick = Date.now()
    const { file, time } = t.place(this.position)
    const audio = this.#element()
    if (this.#file !== file) this.#load(file, time)
    audio.volume = 1
    this.#start(audio)
    this.#announce()
  }

  pause() {
    if (!this.playing) return
    this.playing = false
    this.#audio?.pause()
    this.#log.flush()
    this.#save()
    this.#announce()
  }

  seek(position: number) {
    const t = this.timeline
    if (!t) return
    this.position = t.clamp(position)
    // "Until the end of the chapter" follows to wherever one goes.
    if (this.sleep && 'chapter' in this.sleep) this.sleep = { chapter: t.chapterAt(this.position).index }
    const { file, time } = t.place(this.position)
    if (this.#file !== file) {
      this.#load(file, time)
      if (this.playing) this.#start(this.#element())
    } else if (this.#pending !== null) this.#pending = time
    else if (this.#audio) this.#audio.currentTime = time
    if (!this.playing) this.#save()
  }

  skip(seconds: number) {
    this.seek(this.position + seconds)
  }

  nextChapter() {
    const next = this.chapter && this.timeline?.chapters[this.chapter.index + 1]
    if (next) this.seek(next.start)
  }

  previousChapter() {
    const c = this.chapter
    if (!c || !this.timeline) return
    const back = this.position - c.start < RESTART_AFTER ? this.timeline.chapters[c.index - 1] : c
    this.seek((back ?? c).start)
  }

  setSpeed(speed: number) {
    ui.update({ listenSpeed: speed })
    if (this.#audio) this.#audio.defaultPlaybackRate = this.#audio.playbackRate = this.speed
  }

  sleepIn(minutes: number) {
    this.sleep = { left: minutes * 60 }
    if (this.#audio) this.#audio.volume = 1
  }

  sleepAtChapterEnd() {
    if (this.chapter) this.sleep = { chapter: this.chapter.index }
    if (this.#audio) this.#audio.volume = 1
  }

  cancelSleep() {
    this.sleep = null
    if (this.#audio) this.#audio.volume = 1
  }

  locator(): string {
    return audioLocator(this.timeline!.place(this.position))
  }

  #element(): HTMLAudioElement {
    if (this.#audio) return this.#audio
    const audio = new Audio()
    audio.preload = 'auto'
    audio.preservesPitch = true
    // Events of a player already closed are ignored.
    const on = (name: string, run: () => void) => audio.addEventListener(name, () => audio === this.#audio && run())
    on('loadedmetadata', () => {
      audio.playbackRate = this.speed
      if (this.#pending) audio.currentTime = this.#pending
      this.#pending = null
    })
    on('timeupdate', () => this.#moved(audio))
    on('ended', () => this.#fileEnded())
    on('pause', () => {
      // Paused from outside (not by us, and not between two files).
      if (this.playing && this.#pending === null && !audio.ended) this.pause()
    })
    on('error', () => {
      const unsupported = audio.error?.code === MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED || audio.error?.code === MediaError.MEDIA_ERR_DECODE
      const kind = this.book?.metadata.format_version ?? 'audio'
      this.#fail(
        unsupported
          ? tr('This computer could not play the file. It may be damaged, or the system may lack a decoder for {kind} files.', { kind })
          : tr('The file could not be read.'),
      )
    })
    this.#audio = audio
    return audio
  }

  #load(file: number, time: number) {
    const audio = this.#element()
    this.#file = file
    this.#pending = time
    audio.defaultPlaybackRate = this.speed
    audio.src = this.#info!.urls[file]
  }

  #start(audio: HTMLAudioElement) {
    audio.play().catch((e: unknown) => {
      // AbortError: another file was asked for. Real errors come as events.
      if (audio === this.#audio && (e as DOMException)?.name === 'NotAllowedError') this.pause()
    })
  }

  #moved(audio: HTMLAudioElement) {
    const t = this.timeline
    if (!t || this.#pending !== null || this.#file < 0) return
    const place = { file: this.#file, time: audio.currentTime }
    // A file can be a bit longer than its tags say: never run into the next.
    const end = this.#file + 1 < this.#info!.files ? t.position({ file: this.#file + 1, time: 0 }) : t.seconds
    this.position = Math.min(t.position(place), Math.max(0, end - 0.05))
    if (this.playing && this.#chapterOver()) this.pause()
  }

  /** Whether "until the end of the chapter" has been reached. */
  #chapterOver(): boolean {
    if (!this.sleep || !('chapter' in this.sleep) || !this.chapter || this.chapter.index <= this.sleep.chapter) return false
    this.position = this.chapter.start
    this.sleep = null
    return true
  }

  #fileEnded() {
    const t = this.timeline!
    if (this.#file + 1 >= this.#info!.files) {
      this.position = t.seconds
      this.sleep = null
      this.pause()
      return
    }
    this.position = t.position({ file: this.#file + 1, time: 0 })
    const stop = this.#chapterOver()
    const { file, time } = t.place(this.position)
    this.#load(file, time)
    if (stop) this.pause()
    else if (this.playing) this.#start(this.#element())
  }

  /** Once a second: sleep timer, listening time and saving. */
  #tick() {
    const now = Date.now()
    if (!this.playing) return
    const passed = (now - this.#lastTick) / 1000
    this.#lastTick = now
    this.#log.activity()
    this.#log.tick()
    if (now - this.#saved.at > SAVE_EVERY_MS) this.#save()
    if (this.sleep && 'left' in this.sleep) {
      const left = this.sleep.left - passed
      if (left <= 0) {
        this.sleep = null
        this.pause()
      } else {
        this.sleep = { left }
        if (this.#audio) this.#audio.volume = Math.min(1, left / FADE_SECONDS)
      }
    }
  }

  #save() {
    const t = this.timeline
    if (!this.book || !t || this.#saved.position === this.position) return
    this.#saved = { at: Date.now(), position: this.position }
    const finished = this.position >= t.seconds - 1
    const locator = this.locator()
    const percent = finished ? 1 : this.position / t.seconds
    this.book.progress = { locator, percent, updated_at: Math.floor(Date.now() / 1000), finished }
    api
      .setProgress(this.book.id, locator, percent, finished)
      .then(() => !this.playing && library.changed())
      .catch((e) => console.error('saving the place failed', e))
  }

  #fail(message: string) {
    this.playing = false
    this.#audio?.pause()
    this.error = message
    this.status = 'error'
    this.#announce()
  }

  /** Tells the system what is playing, for its media keys and panel. */
  #announce() {
    const session = navigator.mediaSession
    if (!session || typeof MediaMetadata === 'undefined') return
    const on = (action: MediaSessionAction, run: () => void) => {
      try {
        session.setActionHandler(action, this.book ? run : null)
      } catch {
        // Not every web view knows every key.
      }
    }
    session.metadata = this.book
      ? new MediaMetadata({ title: this.chapter?.title ?? this.title, album: this.title, artist: this.book.metadata.authors.join(', ') })
      : null
    session.playbackState = !this.book ? 'none' : this.playing ? 'playing' : 'paused'
    on('play', () => this.play())
    on('pause', () => this.pause())
    on('seekbackward', () => this.skip(-back()))
    on('seekforward', () => this.skip(forward()))
    on('previoustrack', () => this.previousChapter())
    on('nexttrack', () => this.nextChapter())
  }
}

export const player = new AudioPlayer()
