import { describe, expect, it } from 'vitest'
import { Timeline, audioLocator, clock, placeFromLocator, timeLeft } from './timeline'

const chapter = (title: string, file: number, start: number, seconds: number) => ({ title, file, start, seconds })
// Two files: the first holds two chapters.
const book = new Timeline({ files: 2, chapters: [chapter('One', 0, 0, 60), chapter('Two', 0, 60, 30), chapter('Three', 1, 0, 100)] })

describe('timeline', () => {
  it('joins files into one line', () => {
    expect(book.seconds).toBe(190)
    expect(book.chapters.map((c) => c.start)).toEqual([0, 60, 90])
    expect(book.place(75)).toEqual({ file: 0, time: 75 })
    expect(book.place(90)).toEqual({ file: 1, time: 0 })
    expect(book.position({ file: 1, time: 12 })).toBe(102)
    for (const p of [0, 59.5, 60, 89.9, 90, 190]) expect(book.position(book.place(p))).toBeCloseTo(p)
  })

  it('finds the chapter', () => {
    expect([0, 59, 60, 89, 90, 190].map((p) => book.chapterAt(p).title)).toEqual(['One', 'One', 'Two', 'Two', 'Three', 'Three'])
  })

  it('stays inside the book', () => {
    expect(book.place(-5)).toEqual({ file: 0, time: 0 })
    expect(book.position({ file: 1, time: 9999 })).toBe(190)
    expect(book.position({ file: 7, time: 3 })).toBe(190)
    expect(book.clamp(NaN)).toBe(0)
  })

  it('skips files that could not be read', () => {
    const t = new Timeline({ files: 3, chapters: [chapter('A', 0, 0, 10), chapter('Broken', 1, 0, 0), chapter('C', 2, 0, 10)] })
    expect(t.place(10)).toEqual({ file: 2, time: 0 })
    expect(t.chapterAt(10).title).toBe('C')
  })
})

it('saved places round-trip and foreign ones are ignored', () => {
  expect(placeFromLocator(audioLocator({ file: 3, time: 61.24 }))).toEqual({ file: 3, time: 61.2 })
  for (const bad of [undefined, null, '', 'page:3', 'epubcfi(/6/4)', 'audio:x:1', 'audio:1']) expect(placeFromLocator(bad)).toBeNull()
})

it('times read well', () => {
  expect([0, 9.9, 75, 3675].map(clock)).toEqual(['0:00', '0:09', '1:15', '1:01:15'])
  expect([10, 480, 3600, 11520].map(timeLeft)).toEqual(['less than a minute', '8 min', '1 h', '3 h 12 min'])
})
