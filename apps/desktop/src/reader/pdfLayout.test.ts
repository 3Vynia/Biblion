import { describe, expect, it } from 'vitest'
import { SLICE, pageAt, piecesBetween } from './pdfLayout'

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
