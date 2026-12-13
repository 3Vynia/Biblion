// Where highlights and bookmarks are on books made of pages (PDF, comics and
// scans). The place is written after the page number, in ten-thousandths of
// its size, so it holds at any zoom: "page:12@x,y,w,h;x,y,w,h/13@x,y,w,h".
// Pure functions.

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

/** What is marked on one page, as fractions of its size. */
export interface Part {
  page: number
  rects: Rect[]
}

/** The longest position the library accepts, with some room. */
const MAX_LENGTH = 4000
const UNIT = 10_000

const clamp = (n: number) => Math.min(1, Math.max(0, n))
const unit = (n: number) => Math.round(clamp(n) * UNIT)

export function bounds(rects: readonly Rect[]): Rect {
  const x = Math.min(...rects.map((r) => r.x))
  const y = Math.min(...rects.map((r) => r.y))
  return { x, y, w: Math.max(...rects.map((r) => r.x + r.w)) - x, h: Math.max(...rects.map((r) => r.y + r.h)) - y }
}

export function marksLocator(parts: readonly Part[]): string {
  const write = (list: readonly Part[]) =>
    'page:' + list.map((p) => `${p.page}@${p.rects.map((r) => [r.x, r.y, r.w, r.h].map(unit).join(',')).join(';')}`).join('/')
  const exact = write(parts)
  return exact.length <= MAX_LENGTH ? exact : write(parts.map((p) => ({ ...p, rects: [bounds(p.rects)] })))
}

/** A page, or a height of it: pages can be as long as a whole chapter. */
export const placeLocator = (page: number, y = 0) => (unit(y) ? marksLocator([{ page, rects: [{ x: 0, y, w: 0, h: 0 }] }]) : `page:${page}`)

/** The parts of a position; a page alone has no rectangles. */
export function partsOf(locator: string | null | undefined): Part[] {
  const m = /^page:(.+)$/.exec(locator ?? '')
  if (!m) return []
  const parts: Part[] = []
  for (const piece of m[1].split('/')) {
    const [page, marks] = piece.split('@')
    if (!/^\d+$/.test(page)) return []
    const rects = (marks ? marks.split(';') : []).map((r) => r.split(',').map((n) => Number(n) / UNIT))
    if (rects.some((r) => r.length !== 4 || r.some((n) => !Number.isFinite(n)))) return []
    parts.push({ page: Number(page), rects: rects.map(([x, y, w, h]) => ({ x, y, w, h })) })
  }
  return parts
}

/** Page and height of a position, to go there. */
export function placeOf(locator: string | null | undefined): { page: number; y: number } | null {
  const first = partsOf(locator)[0]
  if (!first) return null
  return { page: first.page, y: first.rects.length ? bounds(first.rects).y : 0 }
}

/** One rectangle for each line, out of the many pieces a line of text has. */
export function joinLines(rects: readonly Rect[]): Rect[] {
  const lines: Rect[] = []
  for (const r of [...rects].filter((r) => r.w > 0 && r.h > 0).sort((a, b) => a.y - b.y || a.x - b.x)) {
    const line = lines.find((l) => {
      const shared = Math.min(l.y + l.h, r.y + r.h) - Math.max(l.y, r.y)
      // Close in the line too: columns side by side stay apart.
      const apart = Math.max(r.x - (l.x + l.w), l.x - (r.x + r.w))
      return shared > Math.min(l.h, r.h) * 0.5 && apart < 0.03
    })
    if (line) Object.assign(line, bounds([line, r]))
    else lines.push({ ...r })
  }
  return lines
}

export function contains(rects: readonly Rect[], x: number, y: number): boolean {
  return rects.some((r) => x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h)
}
