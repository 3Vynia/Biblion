// Which parts of which pages the PDF reader keeps drawn. Pages are drawn in
// slices, so a page as long as a webtoon chapter costs no more than the part
// of it near the screen, at full resolution. Pure functions.

/** Height of a slice, in CSS pixels. */
export const SLICE = 1024

export interface Piece {
  page: number
  slice: number
}

/** Pages longer than this, against their width, are strips. */
const LONGEST_PAGE = 3

export interface Size {
  w: number
  h: number
}

/**
 * The scale of each page. They all come out equally wide, whatever the size
 * of each one: `zoom` is that width against the one of the first page. With
 * `page`, it is the width at which the first page fits whole in the window;
 * strips as long as a chapter do not count, or everything would be tiny.
 */
export function pageScales(sizes: readonly Size[], fit: 'width' | 'page' | 'custom', zoom: number, width: number, height: number): number[] {
  let across = width
  if (fit === 'custom') across = zoom * (sizes[0]?.w ?? 1)
  if (fit === 'page') {
    const whole = sizes.find(({ w, h }) => h <= w * LONGEST_PAGE)
    if (whole) across = Math.min(width, (height * whole.w) / whole.h)
  }
  return sizes.map(({ w }) => across / w)
}

/** Index of the page at `y`, given the top of every page. */
export function pageAt(tops: readonly number[], count: number, y: number): number {
  let lo = 0
  let hi = count - 1
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1
    if (tops[mid] <= y) lo = mid
    else hi = mid - 1
  }
  return Math.max(0, lo)
}

/** The slices between `from` and `to`, the ones on screen (around `middle`) first. */
export function piecesBetween(tops: readonly number[], heights: readonly number[], from: number, to: number, middle: number): Piece[] {
  const out: (Piece & { far: number })[] = []
  for (let page = pageAt(tops, heights.length, from); page < heights.length && tops[page] < to; page++) {
    const slices = Math.max(1, Math.ceil(heights[page] / SLICE))
    const first = Math.max(0, Math.floor((from - tops[page]) / SLICE))
    const last = Math.min(slices - 1, Math.floor((to - tops[page]) / SLICE))
    for (let slice = first; slice <= last; slice++) {
      const top = tops[page] + slice * SLICE
      const bottom = Math.min(top + SLICE, tops[page] + heights[page])
      out.push({ page, slice, far: middle < top ? top - middle : middle > bottom ? middle - bottom : 0 })
    }
  }
  return out.sort((a, b) => a.far - b.far).map(({ page, slice }) => ({ page, slice }))
}
