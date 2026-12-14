// The text of a chapter as it is read aloud: paragraphs, sentences, and the
// pieces of a sentence that are asked for at once.

const BLOCKS = new Set(
  'address article aside blockquote body caption dd details dialog div dl dt figcaption figure footer form h1 h2 h3 h4 h5 h6 header hr li main nav ol p pre section table tbody td th tr ul'.split(' '),
)
const SILENT = new Set(['script', 'style', 'rt', 'rp', 'svg', 'math', 'audio', 'video', 'template', 'noscript'])
/** Longest piece: longer ones take too long to arrive. */
export const MAX_PIECE = 170

// A full stop after these does not end the sentence.
const SHORT =
  /(?:^|[\s(«“"'¿¡—-])(?:sr|sra|srta|sres|dr|dra|dña|ud|uds|vd|vds|sta|sto|mr|mrs|ms|st|prof|profa|pág|págs|pp|núm|nº|cap|vol|vols|art|fig|vs|ej|aprox|jr|rev|gen|capt|lt|mme|mlle|bzw|sig|sigg)\.$/iu
const INITIAL = /(?:^|[\s.(«“"'¿¡—-])\p{Lu}\.$/u
/** A dash that opens what someone says, stuck to the sentence before. */
const SPEECH = /(?<=[.!?…]["”»]?\s+)(?=[—–]\s?[¿¡«"“]*\p{Lu})/u

/** Where each sentence starts and ends, spaces around it left out. */
export function sentencesOf(text: string, lang: string): [number, number][] {
  const out: [number, number][] = []
  const trimmed = ([from, to]: [number, number]): [number, number] => {
    const part = text.slice(from, to)
    return [from + part.length - part.trimStart().length, to - part.length + part.trimEnd().length]
  }
  let open: [number, number] | null = null
  const found = [...new Intl.Segmenter(lang, { granularity: 'sentence' }).segment(text)].flatMap(({ index, segment }) => {
    let at = index
    return segment.split(SPEECH).map((part) => ({ index: (at += part.length) - part.length, segment: part }))
  })
  for (const { index, segment } of found) {
    const before: string = open ? text.slice(...open).trimEnd() : ''
    // “—¡Hola! —dijo ella.” is one sentence, and so is “El Sr. Pérez”.
    const goesOn = open && (SHORT.test(before) || INITIAL.test(before) || /^[^\p{L}\p{N}]*\p{Ll}/u.test(segment) || !/[\p{L}\p{N}]/u.test(segment))
    if (open && goesOn) open[1] = index + segment.length
    else {
      if (open) out.push(trimmed(open))
      open = [index, index + segment.length]
    }
  }
  if (open) out.push(trimmed(open))
  return out.filter(([a, b]) => /[\p{L}\p{N}]/u.test(text.slice(a, b)))
}

/** Cuts a long sentence where a reader would take a breath. */
export function piecesOf(text: string, max = MAX_PIECE): [number, number][] {
  const out: [number, number][] = []
  let from = 0
  while (text.length - from > max) {
    const part = text.slice(from, from + max)
    const breath = [...part.matchAll(/[,;:…—)](?=\s)/g)].map((m) => m.index + 1).filter((i) => i > max / 4)
    const space = part.lastIndexOf(' ')
    const cut = breath.at(-1) ?? (space > 0 ? space : max)
    out.push([from, from + cut])
    from += cut
    while (text[from] === ' ') from++
  }
  if (from < text.length) out.push([from, text.length])
  return out
}

/**
 * The same pieces with the first ones short, so that the voice is heard soon:
 * while a short piece plays, the next one is made.
 */
export function quickStart(text: string, pieces: [number, number][]): [number, number][] {
  const out: [number, number][] = []
  let [first, ...rest] = pieces
  for (let i = 0; i < 2 && first && first[1] - first[0] >= 50; i++) {
    const breath = [...text.slice(first[0], first[0] + 90).matchAll(/[,;:](?=\s)/g)].find((m) => m.index >= 14)
    if (!breath) break
    const cut = first[0] + breath.index + 1
    out.push([first[0], cut])
    first = [cut + 1, first[1]]
  }
  return first ? [...out, first, ...rest] : out
}

export interface Sentence {
  /** Its place: paragraph, and sentence in it. */
  place: [number, number]
  text: string
  /** The last one of its paragraph. */
  last: boolean
  /** The part between two characters of `text`, on the page. */
  range(from?: number, to?: number): Range
}

interface Block {
  /** Null where a line break stands. */
  parts: { node: Text | null; text: string }[]
  sentences?: Sentence[]
}

/** The number of a note, which nobody would read. */
function isNoteMark(el: Element): boolean {
  const name = el.localName
  if (name !== 'a' && name !== 'sup') return false
  const type = `${el.getAttribute('epub:type') ?? ''} ${el.getAttributeNS?.('http://www.idpf.org/2007/ops', 'type') ?? ''} ${el.getAttribute('role') ?? ''}`
  if (/noteref/.test(type)) return true
  const inside = name === 'sup' || el.parentElement?.localName === 'sup' || !!el.querySelector('sup')
  return inside && /^[\s[(]*[\d*†‡]+[\])\s]*$/.test(el.textContent ?? '')
}

export class ChapterText {
  readonly doc: Document
  readonly #lang: string
  readonly #blocks: Block[] = []

  constructor(doc: Document, lang: string) {
    this.doc = doc
    this.#lang = lang
    const walker = doc.createTreeWalker(doc.body ?? doc.documentElement, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, (node) => {
      if (node.nodeType !== Node.ELEMENT_NODE) return NodeFilter.FILTER_ACCEPT
      const el = node as Element
      return SILENT.has(el.localName) || isNoteMark(el) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT
    })
    let owner: Element | null = null
    let block: Block | null = null
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (node.nodeType === Node.ELEMENT_NODE) {
        if ((node as Element).localName === 'br') block?.parts.push({ node: null, text: ' ' })
        continue
      }
      let parent = node.parentElement
      while (parent && parent !== doc.body && !BLOCKS.has(parent.localName)) parent = parent.parentElement
      // Back in a paragraph after a block inside it: a new one too.
      if (!block || parent !== owner) this.#blocks.push((block = { parts: [] }))
      owner = parent
      block.parts.push({ node: node as Text, text: (node as Text).data })
    }
    this.#blocks = this.#blocks.filter((b) => b.parts.some((p) => p.node && p.text.trim()))
  }

  #sentences(i: number): Sentence[] {
    const block = this.#blocks[i]
    if (block.sentences) return block.sentences
    // Line ends in the file are only spaces.
    const text = block.parts.map((p) => p.text).join('').replace(/\s/g, ' ')
    const spot = (at: number, end: boolean): [Text, number] => {
      let last: [Text, number] | null = null
      for (const { node, text } of block.parts) {
        if (node) {
          if (end ? at <= text.length : at < text.length) return [node, Math.max(0, at)]
          last = [node, text.length]
        }
        at -= text.length
      }
      return last!
    }
    const places = sentencesOf(text, this.#lang)
    block.sentences = places
      .map(([a, b], n): Sentence => ({
        place: [i, n],
        text: text.slice(a, b),
        last: n === places.length - 1,
        range: (from = 0, to = b - a) => {
          const range = this.doc.createRange()
          range.setStart(...spot(a + from, false))
          range.setEnd(...spot(a + to, true))
          return range
        },
      }))
      // Notes and the like that the page does not show.
      .filter((s) => s.range().getClientRects().length > 0)
      .map((s, n, all) => ({ ...s, place: [i, n], last: n === all.length - 1 }))
    return block.sentences
  }

  /** The first sentence that ends after the start of a range. */
  from(start: Range | null): Sentence | null {
    let i = 0
    if (start && start.startContainer.ownerDocument === this.doc) {
      const before = (node: Text, offset: number) => start.comparePoint(node, offset) < 0
      const ends = (b: Block) => [...b.parts].reverse().find((p) => p.node)!
      while (i < this.#blocks.length && before(ends(this.#blocks[i]).node!, ends(this.#blocks[i]).text.length)) i++
      for (const s of i < this.#blocks.length ? this.#sentences(i) : []) {
        const r = s.range()
        if (start.comparePoint(r.endContainer, r.endOffset) >= 0) return s
      }
      i++
    }
    for (; i < this.#blocks.length; i++) if (this.#sentences(i).length) return this.#sentences(i)[0]
    return null
  }

  next([block, n]: [number, number]): Sentence | null {
    const same = this.#sentences(block)[n + 1]
    if (same) return same
    for (let i = block + 1; i < this.#blocks.length; i++) if (this.#sentences(i).length) return this.#sentences(i)[0]
    return null
  }

  previous([block, n]: [number, number]): Sentence | null {
    if (n > 0) return this.#sentences(block)[n - 1]
    for (let i = block - 1; i >= 0; i--) if (this.#sentences(i).length) return this.#sentences(i).at(-1)!
    return null
  }
}
