import { describe, expect, it } from 'vitest'
import { SLICE, pageAt, pageScales, piecesBetween } from './pdfLayout'

describe('page sizes', () => {
  const sizes = [{ w: 750, h: 750 }, { w: 720, h: 7700 }, { w: 374, h: 538 }]
  const widths = (scales: number[]) => scales.map((k, i) => Math.round(sizes[i].w * k))

  it('makes every page equally wide, whatever its size', () => {
    expect(widths(pageScales(sizes, 'width', 1, 900, 600))).toEqual([900, 900, 900])
    expect(widths(pageScales(sizes, 'custom', 2, 900, 600))).toEqual([1500, 1500, 1500])
  })

  it('shows the first page whole, and the others as wide', () => {
    expect(widths(pageScales(sizes, 'page', 1, 900, 600))).toEqual([600, 600, 600])
    // A strip at the start does not decide.
    expect(pageScales([sizes[1], sizes[0]], 'page', 1, 900, 600).map((k, i) => Math.round([720, 750][i] * k))).toEqual([600, 600])
    // Only strips: the width of the window.
    expect(pageScales([sizes[1]], 'page', 1, 900, 600)[0] * 720).toBeCloseTo(900)
  })
})

describe('pages in slices', () => {
  it('finds the page at a height', () => {
    const tops = [24, 1040, 2056]
    expect([0, 24, 1039, 1040, 9999].map((y) => pageAt(tops, 3, y))).toEqual([0, 0, 0, 1, 2])
  })

  it('keeps whole pages when they are short, nearest first', () => {
    const pieces = piecesBetween([24, 840, 1656, 2472], [800, 800, 800, 800], 900, 2000, 1700)
    expect(pieces).toEqual([{ page: 2, slice: 0 }, { page: 1, slice: 0 }])
  })

  it('takes only the near part of a very long page', () => {
    const height = SLICE * 9.5
    const pieces = piecesBetween([0, height + 16], [height, height], SLICE * 4.2, SLICE * 6.1, SLICE * 5.5)
    expect(pieces.map((p) => p.slice)).toEqual([5, 4, 6])
    expect(pieces.every((p) => p.page === 0)).toBe(true)
    // The end of a page is a shorter slice, not one more.
    expect(piecesBetween([0], [height], height - 10, height + 500, height).map((p) => p.slice)).toEqual([9])
  })
})
