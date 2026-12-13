// An audiobook as one line of time, whatever files it is made of.

import { formatReadingTime } from '../readingStats'
import { tr } from '../i18n.svelte'
import type { AudioBookInfo } from '../types'

export interface Chapter {
  index: number
  title: string
  /** Seconds from the start of the book. */
  start: number
  seconds: number
}

export interface Place {
  file: number
  /** Seconds into that file. */
  time: number
}

export class Timeline {
  readonly chapters: Chapter[]
  readonly seconds: number
  /** Where each file starts in the book. */
  #files: number[]

  constructor(book: Pick<AudioBookInfo, 'files' | 'chapters'>) {
    this.#files = Array.from({ length: book.files }, () => 0)
    let at = 0
    let file = -1
    this.chapters = book.chapters.map((c, index) => {
      for (; file < c.file; file++) this.#files[file + 1] = at
      const chapter = { index, title: c.title, start: at, seconds: c.seconds }
      at += c.seconds
      return chapter
    })
    this.seconds = at
  }

  clamp(position: number): number {
    return Number.isFinite(position) ? Math.min(this.seconds, Math.max(0, position)) : 0
  }

  place(position: number): Place {
    const p = this.clamp(position)
    let file = 0
    while (file + 1 < this.#files.length && this.#files[file + 1] <= p) file++
    return { file, time: p - this.#files[file] }
  }

  position({ file, time }: Place): number {
    return this.clamp((this.#files[file] ?? this.seconds) + Math.max(0, time))
  }

  chapterAt(position: number): Chapter {
    const p = this.clamp(position)
    let found = this.chapters[0]
    for (const c of this.chapters) if (c.start <= p && c.seconds > 0) found = c
    return found
  }
}

/** Saved positions name the file, so they survive small changes in length. */
export const audioLocator = ({ file, time }: Place) => `audio:${file}:${time.toFixed(1)}`

export function placeFromLocator(locator: string | null | undefined): Place | null {
  const m = /^audio:(\d+):(\d+(?:\.\d+)?)$/.exec(locator ?? '')
  return m ? { file: Number(m[1]), time: Number(m[2]) } : null
}

/** 75 → "1:15", 3675 → "1:01:15". */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  const pad = (n: number) => String(n).padStart(2, '0')
  const h = Math.floor(s / 3600)
  const m = Math.floor(s / 60) % 60
  return h ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`
}

/** "3 h 12 min", "8 min", "less than a minute". */
export function timeLeft(seconds: number): string {
  const min = Math.round(seconds / 60)
  if (min < 1) return tr('less than a minute')
  const h = Math.floor(min / 60)
  return h ? formatReadingTime(min * 60) : tr('{min} min', { min })
}
