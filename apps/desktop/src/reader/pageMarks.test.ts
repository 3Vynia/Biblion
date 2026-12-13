import { describe, expect, it } from 'vitest'
import { pageFromLocator } from './comicLayout'
import { contains, joinLines, marksLocator, partsOf, placeLocator, placeOf } from './pageMarks'

describe('marks on pages', () => {
  it('writes and reads what is marked, on one page or more', () => {
    const parts = [
      { page: 3, rects: [{ x: 0.1, y: 0.9, w: 0.5, h: 0.02 }, { x: 0.1, y: 0.95, w: 0.25, h: 0.02 }] },
      { page: 4, rects: [{ x: 0.1, y: 0.05, w: 0.3, h: 0.02 }] },
    ]
    const locator = marksLocator(parts)
    expect(locator).toBe('page:3@1000,9000,5000,200;1000,9500,2500,200/4@1000,500,3000,200')
    expect(partsOf(locator)).toEqual(parts)
    expect(placeOf(locator)).toEqual({ page: 3, y: 0.9 })
    expect(pageFromLocator(locator)).toBe(3)
  })

  it('keeps the height of a bookmark on a long page', () => {
    expect(placeLocator(7)).toBe('page:7')
    expect(placeOf('page:7')).toEqual({ page: 7, y: 0 })
    expect(placeOf(placeLocator(7, 0.4321))).toEqual({ page: 7, y: 0.4321 })
  })

  it('does not trust what it reads', () => {
    for (const bad of [null, '', 'epubcfi(/6/4)', 'page:x', 'page:1@1,2,3', 'page:1@a,b,c,d', 'audio:0:92']) expect(partsOf(bad)).toEqual([])
    expect(placeOf('epubcfi(/6/4)')).toBeNull()
  })

  it('never grows too long to be saved', () => {
    const rects = Array.from({ length: 400 }, (_, i) => ({ x: 0.1, y: i / 400, w: 0.8, h: 0.002 }))
    const locator = marksLocator([{ page: 1, rects }])
    expect(locator.length).toBeLessThan(4096)
    expect(partsOf(locator)[0].rects).toHaveLength(1)
  })

  it('joins the pieces of a line, not two columns', () => {
    const piece = (x: number, y: number) => ({ x, y, w: 0.1, h: 0.02 })
    const lines = joinLines([piece(0.1, 0.1), piece(0.2, 0.101), piece(0.6, 0.1), piece(0.1, 0.13), { x: 0.5, y: 0.1, w: 0, h: 0.02 }])
    expect(lines).toHaveLength(3)
    expect(lines[0].w).toBeCloseTo(0.2)
  })

  it('knows what is under the pointer', () => {
    const rects = [{ x: 0.1, y: 0.1, w: 0.2, h: 0.1 }]
    expect(contains(rects, 0.2, 0.15)).toBe(true)
    expect(contains(rects, 0.5, 0.15)).toBe(false)
  })
})
