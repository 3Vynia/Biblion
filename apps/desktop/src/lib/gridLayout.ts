// Geometry for the virtualised cover grid. Pure functions so they can be
// tested without a browser.

export interface GridMetrics {
  columns: number
  cardWidth: number
  coverHeight: number
  rowHeight: number
  rows: number
  totalHeight: number
}

export const GAP = 20
export const CAPTION = 52
export const COVER_RATIO = 1.5 // 360x540 thumbnails
/** Cards grow to fill the row, but not beyond this factor of the minimum. */
export const MAX_GROWTH = 1.35

export function gridMetrics(width: number, total: number, minCard = 150, caption = CAPTION, ratio = COVER_RATIO): GridMetrics {
  const usable = Math.max(1, width)
  const columns = Math.max(1, Math.floor((usable + GAP) / (minCard + GAP)))
  const cardWidth = Math.min((usable - GAP * (columns - 1)) / columns, minCard * MAX_GROWTH)
  const coverHeight = Math.round(cardWidth * ratio)
  const rowHeight = coverHeight + caption + GAP
  const rows = Math.ceil(Math.max(0, total) / columns)
  return { columns, cardWidth, coverHeight, rowHeight, rows, totalHeight: rows * rowHeight }
}

/** Rows to render for a viewport, plus `overscan` rows above and below. */
export function visibleRows(m: GridMetrics, scrollTop: number, viewportHeight: number, overscan = 3) {
  if (m.rows === 0) return { firstRow: 0, lastRow: -1 }
  const firstRow = Math.max(0, Math.floor(scrollTop / m.rowHeight) - overscan)
  const lastRow = Math.min(m.rows - 1, Math.ceil((scrollTop + viewportHeight) / m.rowHeight) + overscan)
  return { firstRow, lastRow }
}
