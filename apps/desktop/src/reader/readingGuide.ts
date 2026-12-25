// The reading guide moves from line to line of the text itself, so the band
// always sits on a whole line, whatever the font, size or spacing.

export interface Line {
  top: number
  bottom: number
  /** The sides of the paragraph it belongs to, when known. */
  left?: number
  right?: number
}

/** The line of text at a point, as the text's own box, or null on a gap. */
export function lineInDoc(doc: Document, x: number, y: number): Line | null {
  const caret = (doc as Document & { caretRangeFromPoint?: (x: number, y: number) => Range | null }).caretRangeFromPoint?.(x, y)
  const node = caret?.startContainer
  if (!caret || !node || node.nodeType !== Node.TEXT_NODE || !node.textContent) return null
  const at = Math.min(caret.startOffset, node.textContent.length - 1)
  const range = doc.createRange()
  range.setStart(node, Math.max(0, at))
  range.setEnd(node, Math.max(0, at) + 1)
  const box = range.getBoundingClientRect()
  // Far from any text, the caret jumps to the nearest; that is not this line.
  if (!box.height || y < box.top - 2 || y > box.bottom + 2) return null
  const block = (node.parentElement?.closest('p, li, dd, dt, blockquote, h1, h2, h3, h4, h5, h6, td, th, pre, figcaption') ?? node.parentElement)?.getBoundingClientRect()
  return { top: box.top, bottom: box.bottom, left: block?.left, right: block?.right }
}

/** The first line found at any of these x positions. */
export function lineAcross(at: (x: number, y: number) => Line | null, xs: number[], y: number): Line | null {
  for (const x of xs) {
    const line = at(x, y)
    if (line) return line
  }
  return null
}

/** The line after (or before) the one at `from`, looking at most `limit` away. */
export function nextLine(lineAt: (y: number) => Line | null, from: number, dir: 1 | -1, limit = 600): Line | null {
  const here = lineAt(from)
  let y = here ? (dir > 0 ? here.bottom + 1 : here.top - 1) : from
  for (let gone = 0; gone < limit; gone += 2, y += dir * 2) {
    const line = lineAt(y)
    if (line && (!here || Math.abs(line.top - here.top) > 2)) return line
  }
  return null
}

/** Points across a column around `x`, to find short lines too. */
export function probes(x: number, left: number, right: number): number[] {
  const xs = [x]
  for (let d = 40; d < 400; d += 40) xs.push(x - d, x + d)
  return xs.filter((p) => p > left && p < right)
}
