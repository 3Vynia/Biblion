<script lang="ts">
  // PDF reader on pdf.js: a continuous column of pages where only what is
  // near the screen is drawn. The file is read in ranges, the position is
  // saved as "page:N", and pages carry a text layer for selection, copy and
  // the dictionary.
  import { Chapters, drawn as isDrawn } from './chapters.svelte'
  import ChapterCard from './ChapterCard.svelte'
  import ImageViewer from './ImageViewer.svelte'
  import { lineAcross, nextLine, probes, type Line } from './readingGuide'
  import { readerGestures } from '../lib/gestures'
  import { msg, tr, trn } from '../lib/i18n.svelte'
  import { onDestroy, onMount, tick, untrack } from 'svelte'
  import Icon from '../components/Icon.svelte'
  import { api, errorMessage } from '../lib/api'
  import { wordFromSelection } from '../lib/dictionary'
  import { library } from '../lib/library.svelte'
  import { rise } from '../lib/motion'
  import type { Annotation, Book } from '../lib/types'
  import { ui } from '../lib/uiSettings.svelte'
  import AreaPicker, { pagePoint } from './AreaPicker.svelte'
  import { pageLocator } from './comicLayout'
  import DictionaryCard from './DictionaryCard.svelte'
  import { pageAt as findPage, pageScales, piecesBetween, SLICE, type Piece, type Size } from './pdfLayout'
  import { openPdf, pdfjs, renderCover, type PDFDocumentProxy } from './pdf'
  import PdfSettings from './PdfSettings.svelte'
  import { PAGE_COLORS, pageFilter, themeOf, type PdfFit } from './readerSettings'
  import NotesPanel from './NotesPanel.svelte'
  import { joinLines, placeOf, type Part, type Rect } from './pageMarks'
  import PageMarks from './PageMarks.svelte'
  import { PageNotes } from './pageNotes.svelte'
  import PageNotesLayer from './PageNotesLayer.svelte'
  import { readerSettings } from './settingsStore.svelte'
  import AmbiencePanel from '../components/AmbiencePanel.svelte'
  import { ambience } from '../lib/ambience/store.svelte'
  import { rangeFill } from '../lib/rangeFill'
  import { readingLog, trackReading } from '../lib/readingLog'
  import { handleGlobalKey, plain, typing } from '../lib/shortcuts.svelte'

  interface Props {
    book: Book
    startAt?: string
    onclose: () => void
    /** Opens another book in the reader: the next chapter or volume. */
    onopen?: (id: number) => void
  }

  let { book, startAt, onclose, onopen }: Props = $props()

  const PADDING = 24
  const SAVE_DELAY_MS = 800
  const ZOOM_STEPS = [0.25, 0.33, 0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4]
  /** How many screens above and below the viewport stay drawn. */
  const OVERSCAN = 0.75
  /** Documents longer than this are measured as they are read. */
  const MEASURE_PAGES = 1000

  type FitMode = PdfFit | 'custom'
  type Panel = 'outline' | 'search' | 'view' | 'ambience' | 'notes' | null
  interface OutlineItem {
    title: string
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    dest: any
    items: OutlineItem[]
  }

  let doc: PDFDocumentProxy | null = null
  let count = $state(0)
  let status = $state<'loading' | 'ready' | 'error'>('loading')
  let error = $state('')
  /** Unscaled page sizes (points); filled from page 1, refined as pages load. */
  let sizes = $state<Size[]>([])
  let fit = $state<FitMode>('width')
  let customScale = $state(1)
  let current = $state(0)
  let panel = $state<Panel>(null)

  // ── Reading guide ────────────────────────────────────────────────────────
  let stage = $state<HTMLDivElement>()
  let guide = $state<{ y: number; height: number; left: number; width: number } | null>(null)
  let guideX: number | null = null

  /** A line of the page's text at a point of the window: its text layer's box. */
  function textLineAt(x: number, y: number): Line | null {
    for (const el of document.elementsFromPoint(x, y)) {
      if (el.localName !== 'span' || !el.closest('.textLayer') || !el.textContent?.trim()) continue
      const box = el.getBoundingClientRect()
      const page = el.closest('[data-page]')?.getBoundingClientRect()
      return { top: box.top, bottom: box.bottom, left: page?.left, right: page?.right }
    }
    return null
  }

  function guideLineAt() {
    if (!scroller) return null
    const r = scroller.getBoundingClientRect()
    const xs = probes(guideX ?? r.left + r.width / 2, r.left, r.right)
    return (y: number) => lineAcross(textLineAt, xs, y)
  }

  function showGuide(line: Line) {
    if (!stage) return
    const st = stage.getBoundingClientRect()
    const left = (line.left ?? st.left) - st.left
    const right = (line.right ?? st.right) - st.left
    guide = { y: (line.top + line.bottom) / 2 - st.top, height: line.bottom - line.top + 8, left, width: right - left }
  }

  /** A page under a point of the window, and whether it has text to follow. */
  function guidePageAt(x: number, y: number) {
    const el = document.elementsFromPoint(x, y).find((e) => e.matches('[data-page]')) as HTMLElement | undefined
    return el ? { box: el.getBoundingClientRect(), text: !!el.querySelector('.textLayer span') } : null
  }

  /** A scanned page has no text: the band is about one line of a book, and follows freely. */
  const freeHeight = () => Math.round(Math.max(24, Math.min(72, 30 * (scales[current] ?? 1))))

  function freeGuide(y: number, box: DOMRect) {
    const height = freeHeight()
    showGuide({ top: y - height / 2 + 4, bottom: y + height / 2 - 4, left: box.left, right: box.right })
  }

  function onGuideMove(e: PointerEvent) {
    if (!s.guide) return
    guideX = e.clientX
    const line = guideLineAt()?.(e.clientY)
    if (line) return showGuide(line)
    const page = guidePageAt(e.clientX, e.clientY)
    if (page && !page.text) freeGuide(e.clientY, page.box)
  }

  /** The next line, or the one before; past the screen, the page scrolls a little first. */
  function guideStep(dir: 1 | -1, again = true) {
    const lineAt = guideLineAt()
    if (!lineAt || !stage) return
    const st = stage.getBoundingClientRect()
    const from = guide ? guide.y + st.top : st.top + st.height / 2
    const page = guidePageAt(guideX ?? st.left + st.width / 2, from)
    if (page && !page.text) {
      // No text to follow: a step of the band's own height.
      const height = freeHeight()
      const y = from + dir * (height - 8)
      if (y - height / 2 > st.top && y + height / 2 < st.bottom) return freeGuide(y, page.box)
      scroller?.scrollBy({ top: dir * (height - 8) })
      return
    }
    const line = nextLine(lineAt, from, dir, 400)
    if (line && line.top > st.top && line.bottom < st.bottom) return showGuide(line)
    scroller?.scrollBy({ top: dir * Math.max(40, viewHeight / 3) })
    if (again) requestAnimationFrame(() => guide && guideStep(dir, false))
  }

  // ── Pictures ─────────────────────────────────────────────────────────────
  // A double click where a page has no text (a figure, a photo) opens the page
  // large, to look closely.
  let picture = $state<{ src: string; alt: string } | null>(null)
  const PICTURE_MAX = 4000

  async function openPicture(e: MouseEvent) {
    const target = e.target as Element
    const pageEl = target.closest<HTMLElement>('[data-page]')
    if (!pageEl || !doc) return void (barsVisible = !barsVisible)
    if (target.closest('.textLayer span')) return // a word: it is selected
    const p = Number(pageEl.dataset.page)
    const page = await doc.getPage(p + 1)
    const base = page.getViewport({ scale: 1 })
    const viewport = page.getViewport({ scale: Math.min(3, PICTURE_MAX / Math.max(base.width, base.height)) })
    const canvas = document.createElement('canvas')
    canvas.width = Math.floor(viewport.width)
    canvas.height = Math.floor(viewport.height)
    await page.render({ canvas, viewport }).promise
    canvas.toBlob((blob) => {
      if (blob) picture = { src: URL.createObjectURL(blob), alt: tr('Page {p}', { p: p + 1 }) }
    })
  }

  function closePicture() {
    if (picture) URL.revokeObjectURL(picture.src)
    picture = null
  }

  // ── Next and previous chapter ────────────────────────────────────────────
  // svelte-ignore state_referenced_locally
  const chapters = new Chapters(book, onopen, () => flush())
  const atEnd = $derived(status === 'ready' && count > 0 && current >= count - 1)
  $effect(() => {
    if (!atEnd && current > 0) chapters.moved()
  })
  /** Goes to a page; past the last or before the first, offers the chapter beyond. */
  function turnTo(p: number) {
    if (status === 'ready' && p > count - 1) chapters.pastEdge('next')
    else if (status === 'ready' && p < 0) chapters.pastEdge('prev')
    else goToPage(p)
  }
  const PANEL_LABEL = { outline: msg('Contents'), search: msg('Search'), view: msg('View settings'), ambience: msg('Ambience'), notes: msg('Notes') }
  let barsVisible = $state(true)
  let pageField = $state<HTMLInputElement>()
  let outline = $state<OutlineItem[]>([])
  let scroller = $state<HTMLDivElement>()
  let viewWidth = $state(0)
  let viewHeight = $state(0)
  let scrollTop = $state(0)
  let pageInput = $state('')

  const title = $derived(book.metadata.title ?? book.path.split('/').pop() ?? '')
  const s = $derived(readerSettings.value)
  const theme = $derived(themeOf(s.pdfTheme, s))
  const filter = $derived(pageFilter(s.pdfColor, s.pdfBrightness, s.pdfContrast))
  const gap = $derived(s.pdfGap === 'none' ? 0 : 16)

  const scales = $derived(pageScales(sizes, fit, customScale, Math.max(80, viewWidth - PADDING * 2), Math.max(80, viewHeight - PADDING * 2)))
  /** In whole pixels, so that pages and their slices join without a seam. */
  const heights = $derived(sizes.map((z, p) => Math.round(z.h * scales[p])))
  const zoom = $derived(sizes.length ? (scales[current] * sizes[current].w) / sizes[0].w : 1)
  /** Top of each page in the scroll area. */
  const tops = $derived.by(() => {
    const out: number[] = []
    let y = PADDING
    for (const h of heights) {
      out.push(y)
      y += h + gap
    }
    out.push(y - gap + PADDING)
    return out
  })
  const totalHeight = $derived(tops.at(-1) ?? 0)

  const pageAt = (y: number) => findPage(tops, count, y)

  // Current page: the one crossing a line a third down the viewport.
  $effect(() => {
    if (status !== 'ready') return
    // At the bottom the last page is the one read, however short it is.
    current = count > 0 && scrollTop > 0 && scrollTop + viewHeight >= totalHeight - 2 ? count - 1 : pageAt(scrollTop + viewHeight / 3)
  })

  // The reading position as page + fraction of it, so it survives any change
  // of scale (zoom, a panel opening, the window resizing).
  let anchor = { page: 0, within: 0 }
  let lastTops: number[] | null = null

  function saveAnchor() {
    if (!scroller || count === 0) return
    const page = pageAt(scroller.scrollTop)
    anchor = { page, within: (scroller.scrollTop - tops[page]) / Math.max(1, heights[page]) }
  }

  $effect(() => {
    const now = tops
    if (status !== 'ready' || !scroller) return
    if (lastTops && now !== lastTops) {
      const { page, within } = anchor
      scroller.scrollTop = now[page] + within * heights[page]
    }
    lastTops = now
  })

  // ── Rendering ────────────────────────────────────────────────────────────
  const textCache = new Map<number, string>()
  let highlightQuery = $state('')

  interface Drawn {
    page: number
    scale: number
    canvas: HTMLCanvasElement
  }
  const keyOf = (p: Piece) => `${p.page}:${p.slice}`
  const drawn = new Map<string, Drawn>()
  /** Canvases of another zoom, shown until the new ones are ready. */
  const stale = new Map<number, HTMLCanvasElement[]>()
  const layers = new Map<number, { layer: HTMLElement; cancel: () => void }>()
  let wanted: Piece[] = []
  let drawing: { key: string; page: number; scale: number; cancel: () => void } | null = null
  let closed = false

  function slot(p: number) {
    return scroller?.querySelector<HTMLElement>(`[data-page="${p}"]`) ?? null
  }

  /** Without a size, a canvas gives its memory back at once. */
  function discard(canvas: HTMLCanvasElement) {
    canvas.remove()
    canvas.width = canvas.height = 0
  }

  function discardStale(p: number) {
    stale.get(p)?.forEach(discard)
    stale.delete(p)
  }

  /** Frees a page that is no longer near the screen, with its decoded pictures. */
  function release(p: number) {
    for (const [key, d] of drawn) {
      if (d.page !== p) continue
      discard(d.canvas)
      drawn.delete(key)
    }
    discardStale(p)
    layers.get(p)?.cancel()
    layers.get(p)?.layer.remove()
    layers.delete(p)
    doc?.getPage(p + 1).then((page) => {
      if (!wanted.some((w) => w.page === p)) page.cleanup()
    }, () => {})
  }

  async function draw(piece: Piece, at: number) {
    const key = keyOf(piece)
    const el = slot(piece.page)
    if (!doc || !el) {
      wanted = wanted.filter((w) => keyOf(w) !== key)
      return
    }
    let cancelled = false
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    let task: any = null
    drawing = { key, page: piece.page, scale: at, cancel: () => ((cancelled = true), task?.cancel()) }
    const canvas = document.createElement('canvas')
    try {
      const page = await doc.getPage(piece.page + 1)
      if (cancelled) return
      const base = page.getViewport({ scale: 1 })
      const size = sizes[piece.page]
      if (Math.abs(base.width - size.w) > 0.5 || Math.abs(base.height - size.h) > 0.5) {
        // The layout changes, and with it what has to be drawn.
        sizes[piece.page] = { w: base.width, h: base.height }
        return
      }
      const viewport = page.getViewport({ scale: at })
      const dpr = window.devicePixelRatio || 1
      const top = Math.round(piece.slice * SLICE * dpr)
      const bottom = Math.min(Math.round((piece.slice + 1) * SLICE * dpr), Math.ceil(viewport.height * dpr))
      if (bottom <= top) {
        drawn.set(key, { page: piece.page, scale: at, canvas })
        return
      }
      canvas.width = Math.ceil(viewport.width * dpr)
      canvas.height = bottom - top
      canvas.style.top = `${top / dpr}px`
      canvas.style.width = `${canvas.width / dpr}px`
      canvas.style.height = `${canvas.height / dpr}px`
      task = page.render({ canvas, viewport, transform: [dpr, 0, 0, dpr, 0, -top] })
      await task.promise
      if (cancelled) return
      const before = drawn.get(key)
      if (before) discard(before.canvas)
      drawn.set(key, { page: piece.page, scale: at, canvas })
      el.append(canvas)
      drawText(piece.page, at)
    } catch (e) {
      if (!cancelled && (e as { name?: string })?.name !== 'RenderingCancelledException') {
        console.warn(`page ${piece.page + 1} could not be rendered`, e)
        // An empty slice: trying for ever would help nobody.
        drawn.set(key, { page: piece.page, scale: at, canvas })
      }
    } finally {
      if (drawn.get(key)?.canvas !== canvas) discard(canvas)
      drawing = null
    }
  }

  async function drawText(p: number, at: number) {
    if (!doc || layers.has(p)) return
    const layer = document.createElement('div')
    layer.className = 'textLayer'
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    let text: any = null
    let cancelled = false
    layers.set(p, { layer, cancel: () => ((cancelled = true), text?.cancel()) })
    scaleText(layer, at)
    try {
      const page = await doc.getPage(p + 1)
      if (cancelled) return
      text = new pdfjs.TextLayer({ textContentSource: page.streamTextContent(), container: layer, viewport: page.getViewport({ scale: at }) })
      await text.render()
      if (cancelled) return
      slot(p)?.append(layer)
      markHits(layer)
    } catch (e) {
      if (!cancelled) console.warn(`the text of page ${p + 1} could not be read`, e)
    }
  }

  function scaleText(layer: HTMLElement, at: number) {
    layer.style.setProperty('--scale-factor', String(at))
    layer.style.setProperty('--total-scale-factor', String(at))
  }

  // One slice at a time, the nearest first: while scrolling fast, what went by
  // is never drawn.
  async function drawWanted() {
    while (!drawing && !closed) {
      const next = wanted.find((w) => {
        const d = drawn.get(keyOf(w))
        return !d || Math.abs(d.scale - scales[w.page]) > 0.001
      })
      if (!next) {
        for (const p of [...stale.keys()]) discardStale(p)
        return
      }
      await draw(next, scales[next.page])
      // Let the window answer between one slice and the next.
      await new Promise((done) => setTimeout(done))
    }
  }

  /** Keeps what another zoom drew, stretched, until it is drawn again. */
  function keepStretched(scales: number[]) {
    for (const [key, d] of drawn) {
      const at = scales[d.page]
      if (Math.abs(d.scale - at) <= 0.001) continue
      const ratio = at / d.scale
      const { style } = d.canvas
      for (const side of ['top', 'width', 'height'] as const) style[side] = `${parseFloat(style[side]) * ratio}px`
      d.canvas.classList.add('stale')
      stale.set(d.page, [...(stale.get(d.page) ?? []), d.canvas])
      drawn.delete(key)
    }
    for (const [p, { layer }] of layers) scaleText(layer, scales[p])
  }

  // Draw what is near the screen; free what is far away.
  $effect(() => {
    if (status !== 'ready' || !viewHeight) return
    const at = scales
    const near = piecesBetween(tops, heights, scrollTop - viewHeight * OVERSCAN, scrollTop + viewHeight * (1 + OVERSCAN), scrollTop + viewHeight / 2)
    untrack(() => {
      wanted = near
      keepStretched(at)
      const keys = new Set(near.map(keyOf))
      const pages = new Set(near.map((w) => w.page))
      if (drawing && (!keys.has(drawing.key) || Math.abs(drawing.scale - at[drawing.page]) > 0.001)) drawing.cancel()
      for (const p of new Set([...[...drawn.values()].map((d) => d.page), ...layers.keys(), ...stale.keys()])) if (!pages.has(p)) release(p)
      for (const [key, d] of drawn) {
        if (keys.has(key)) continue
        discard(d.canvas)
        drawn.delete(key)
      }
      drawWanted()
    })
  })

  /** Learns the size of every page, so that nothing moves while reading. */
  async function measure() {
    if (!doc || count > MEASURE_PAGES) return
    const found = new Map<number, { w: number; h: number }>()
    const apply = () => {
      if (!found.size || closed) return
      sizes = sizes.map((z, i) => found.get(i) ?? z)
      found.clear()
    }
    for (let p = 0; p < count && !closed; p++) {
      const { width: w, height: h } = (await doc.getPage(p + 1)).getViewport({ scale: 1 })
      const z = sizes[p]
      if (Math.abs(w - z.w) > 0.5 || Math.abs(h - z.h) > 0.5) found.set(p, { w, h })
      if (p % 50 === 49) apply()
    }
    apply()
  }

  // ── Navigation and zoom ──────────────────────────────────────────────────
  function goToPage(p: number) {
    const target = Math.max(0, Math.min(count - 1, p))
    anchor = { page: target, within: 0 }
    if (!scroller) return
    scroller.scrollTop = tops[target] - PADDING / 2
    // Known at once, so that two quick presses move two pages.
    scrollTop = scroller.scrollTop
  }

  /** Goes to a height of a page, which has to be measured first. */
  async function goToPlace(p: number, y: number) {
    const target = Math.max(0, Math.min(count - 1, p))
    if (!y || !doc) return goToPage(target)
    const { width: w, height: h } = (await doc.getPage(target + 1)).getViewport({ scale: 1 })
    if (Math.abs(w - sizes[target].w) > 0.5 || Math.abs(h - sizes[target].h) > 0.5) sizes[target] = { w, h }
    await tick()
    if (!scroller) return
    const down = y * heights[target]
    scroller.scrollTop = tops[target] + Math.max(0, down - viewHeight / 4)
  }

  /** Changes the zoom; the anchor effect keeps the reading position. */
  function zoomTo(mode: FitMode, value?: number) {
    saveAnchor()
    fit = mode
    if (value) customScale = Math.max(0.25, Math.min(5, value))
  }

  function zoomStep(dir: 1 | -1) {
    const now = zoom
    const next = dir > 0 ? ZOOM_STEPS.find((z) => z > now + 0.01) : [...ZOOM_STEPS].reverse().find((z) => z < now - 0.01)
    if (next) zoomTo('custom', next)
  }

  const gestures = readerGestures({
    settings: () => ui.value.gestures,
    // Up and down it scrolls; sideways too, when the page is wider than the window.
    turns: (axis) => axis === 'x' && status === 'ready' && !!scroller && scroller.scrollWidth <= scroller.clientWidth + 1,
    turn: (dir) => turnTo(current + dir),
    step: (dir) => status === 'ready' && turnTo(current + dir),
    zoom: zoomStep,
    close: () => onclose(),
  })

  const togglePanel = (p: Exclude<Panel, null>) => {
    panel = panel === p ? null : p
    barsVisible = true
  }

  function onKey(e: KeyboardEvent) {
    if (picture) return // the picture viewer has the keys
    if (handleGlobalKey(e)) return
    if (status !== 'ready' && e.key === 'Escape') return onclose()
    if (status !== 'ready' || !scroller) return
    if (typing(e)) {
      if (e.key === 'Escape') panel = null
      return
    }
    const ctrl = e.ctrlKey || e.metaKey
    const letter = plain(e) ? e.key.toLowerCase() : ''
    if (s.guide && plain(e) && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault()
      guideStep(e.key === 'ArrowDown' ? 1 : -1)
      return
    }
    if (ctrl && (e.key === '=' || e.key === '+')) zoomStep(1)
    else if (ctrl && e.key === '-') zoomStep(-1)
    else if (ctrl && e.key === '0') zoomTo('width')
    else if (ctrl && e.key === 'f') panel = 'search'
    else if (ctrl || e.altKey) return
    else if (e.key === 'PageDown' || (e.key === ' ' && !e.shiftKey)) scroller.scrollBy({ top: viewHeight - 60 })
    else if (e.key === 'PageUp' || (e.key === ' ' && e.shiftKey)) scroller.scrollBy({ top: -(viewHeight - 60) })
    else if (e.key === 'ArrowRight' || e.key === ']') turnTo(current + 1)
    else if (e.key === 'ArrowLeft' || e.key === '[') turnTo(current - 1)
    else if (e.key === 'Home') goToPage(0)
    else if (e.key === 'End') goToPage(count - 1)
    else if (letter === 't') togglePanel('outline')
    else if (letter === 'a') togglePanel('view')
    else if (letter === 'm') togglePanel('ambience')
    else if (letter === 'n') togglePanel('notes')
    else if (letter === 'b') toggleBookmark()
    else if (letter === 's') markArea()
    else if (letter === 'h') barsVisible = !barsVisible
    else if (letter === 'g') {
      barsVisible = true
      queueMicrotask(() => pageField?.focus())
    } else if (e.key === 'Escape') {
      if (defining) defining = null
      else if (notes.dismiss()) window.getSelection()?.removeAllRanges()
      else if (panel) panel = null
      else onclose()
    } else return
    e.preventDefault()
  }


  // ── Outline ──────────────────────────────────────────────────────────────
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  async function goToDest(dest: any) {
    if (!doc || !dest) return
    try {
      const explicit = typeof dest === 'string' ? await doc.getDestination(dest) : dest
      if (!explicit) return
      const ref = explicit[0]
      const index = typeof ref === 'number' ? ref : await doc.getPageIndex(ref)
      panel = null
      goToPage(index)
    } catch (e) {
      console.warn('could not follow the outline entry', e)
    }
  }

  // ── Search ───────────────────────────────────────────────────────────────
  const fold = (t: string) => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

  async function pageText(p: number): Promise<string> {
    const cached = textCache.get(p)
    if (cached !== undefined) return cached
    const page = await doc!.getPage(p + 1)
    const content = await page.getTextContent()
    const text = content.items.map((i) => ('str' in i ? i.str : '')).join(' ').replace(/\s+/g, ' ')
    textCache.set(p, text)
    return text
  }

  let query = $state('')
  let results = $state<{ page: number; snippet: string }[]>([])
  let searching = $state(false)
  let searchProgress = $state(0)
  let searchRun = 0

  async function search(e?: Event) {
    e?.preventDefault()
    const q = fold(query.trim())
    const run = ++searchRun
    results = []
    highlightQuery = q
    if (q.length < 2 || !doc) return
    searching = true
    for (let p = 0; p < count && run === searchRun; p++) {
      const text = await pageText(p)
      const folded = fold(text)
      let at = folded.indexOf(q)
      while (at >= 0 && results.length < 300) {
        const start = Math.max(0, at - 40)
        results = [...results, { page: p, snippet: (start ? '…' : '') + text.slice(start, at + q.length + 60) + '…' }]
        at = folded.indexOf(q, at + q.length)
      }
      searchProgress = (p + 1) / count
    }
    if (run === searchRun) searching = false
    for (const { layer } of layers.values()) markHits(layer)
  }

  function markHits(layer: HTMLElement) {
    const q = untrack(() => highlightQuery)
    layer.querySelectorAll('span.hit').forEach((s) => s.classList.remove('hit'))
    if (q.length < 2) return
    for (const span of layer.querySelectorAll('span')) if (fold(span.textContent ?? '').includes(q)) span.classList.add('hit')
  }

  // ── Highlights, notes and bookmarks ──────────────────────────────────────
  // svelte-ignore state_referenced_locally
  const notes = new PageNotes(book, () => count)

  /** How far down the current page the screen is, when it does not fit in it. */
  const pageTop = $derived(heights[current] > viewHeight ? Math.min(1, Math.max(0, (scrollTop - tops[current]) / heights[current])) : 0)
  const pageBookmark = $derived(
    (notes.byPage.get(current) ?? []).find(
      ({ annotation: a, rects }) => a.kind === 'bookmark' && Math.abs((rects[0]?.y ?? 0) - pageTop) * heights[current] < viewHeight * 0.9,
    )?.annotation,
  )

  function toggleBookmark() {
    if (pageBookmark) notes.remove(pageBookmark)
    else notes.bookmark(current, pageTop)
  }

  function markArea() {
    panel = null
    notes.toggleMarking()
  }

  function goToAnnotation(a: Annotation) {
    const place = placeOf(a.locator)
    if (place) goToPlace(place.page, place.y)
  }

  /** Where the selected text is, on each of its pages. */
  function selectedParts(range: Range): Part[] {
    const found = new Map<HTMLElement, Rect[]>()
    const root = range.commonAncestorContainer
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    for (let node: Node | null = root.nodeType === Node.TEXT_NODE ? root : walker.nextNode(); node; node = walker.nextNode()) {
      const page = node.parentElement?.closest<HTMLElement>('.textLayer')?.closest<HTMLElement>('[data-page]')
      if (!page || !range.intersectsNode(node)) continue
      const piece = document.createRange()
      piece.setStart(node, node === range.startContainer ? range.startOffset : 0)
      piece.setEnd(node, node === range.endContainer ? range.endOffset : (node.textContent?.length ?? 0))
      const box = page.getBoundingClientRect()
      const rects = [...piece.getClientRects()].map((r) => ({ x: (r.left - box.left) / box.width, y: (r.top - box.top) / box.height, w: r.width / box.width, h: r.height / box.height }))
      found.set(page, [...(found.get(page) ?? []), ...rects])
    }
    return [...found]
      .map(([page, rects]) => ({ page: Number(page.dataset.page), rects: joinLines(rects) }))
      .filter((p) => p.rects.length)
      .sort((a, b) => a.page - b.page)
  }

  // ── Selection: copy and dictionary ───────────────────────────────────────
  let defining = $state<{ word: string; x: number; y: number } | null>(null)

  function onPointerUp(e: PointerEvent) {
    setTimeout(() => {
      const sel = window.getSelection()
      const text = sel?.toString().trim() ?? ''
      if (!sel || sel.isCollapsed || !text || !scroller?.contains(sel.anchorNode)) {
        notes.chosen = notes.card = null
        const at = scroller && pagePoint(scroller, e.clientX, e.clientY)
        if (at) notes.openAt(at.page, at, e.clientX, e.clientY)
        return
      }
      const range = sel.getRangeAt(0)
      const r = range.getBoundingClientRect()
      defining = null
      notes.picked({ x: r.left + r.width / 2, y: r.top, text: text.replace(/\s+/g, ' '), parts: selectedParts(range) })
    }, 10)
  }

  const selectedWord = $derived(notes.chosen?.text ? wordFromSelection(notes.chosen.text) : null)

  async function copySelection() {
    const text = window.getSelection()?.toString().trim() || notes.chosen?.text
    if (text) await navigator.clipboard?.writeText(text).catch(() => {})
    window.getSelection()?.removeAllRanges()
    notes.chosen = null
  }

  function define() {
    const { chosen } = notes
    if (!chosen || !selectedWord) return
    defining = { word: selectedWord, x: chosen.x, y: chosen.y }
    window.getSelection()?.removeAllRanges()
    notes.chosen = null
  }

  // ── Progress ─────────────────────────────────────────────────────────────
  let saveTimer: ReturnType<typeof setTimeout> | undefined
  let dirty = false

  function flush() {
    clearTimeout(saveTimer)
    if (!dirty || count === 0) return
    dirty = false
    const p = untrack(() => current)
    const last = Math.max(0, count - 1)
    api.setProgress(book.id, pageLocator(p), last ? p / last : 1, p >= last).catch((e) => console.error('saving progress failed', e))
  }

  let lastPage = -1
  $effect(() => {
    void current
    if (untrack(() => status) !== 'ready') return
    if (lastPage >= 0 && current !== lastPage) {
      ambience.pageTurned()
      readingLog.pageTurned()
    }
    lastPage = current
    dirty = true
    clearTimeout(saveTimer)
    saveTimer = setTimeout(flush, SAVE_DELAY_MS)
  })

  function jump(e: Event) {
    e.preventDefault()
    const n = Number(pageInput)
    if (Number.isFinite(n)) goToPage(n - 1)
    pageInput = ''
    ;(document.activeElement as HTMLElement | null)?.blur()
  }

  // ── Loading ──────────────────────────────────────────────────────────────
  onMount(() => trackReading(book.id))

  onMount(() => {
    window.addEventListener('keydown', onKey)
    window.addEventListener('mouseup', gestures.mouseup)
    ambience.bookOpened()
    ;(async () => {
      await readerSettings.load()
      fit = s.pdfFit
      doc = await openPdf(book.id)
      const first = (await doc.getPage(1)).getViewport({ scale: 1 })
      count = doc.numPages
      sizes = Array.from({ length: count }, () => ({ w: first.width, h: first.height }))
      doc.getOutline().then((o) => (outline = (o ?? []) as OutlineItem[])).catch(() => {})
      status = 'ready'
      void chapters.load((series) => isDrawn(book, series))
      const saved = placeOf(startAt) ?? placeOf(book.progress?.locator) ?? { page: 0, y: 0 }
      notes.load()
      await tick()
      await goToPlace(saved.page, saved.y)
      measure().catch((e) => !closed && console.warn('could not measure the pages', e))
      // PDFs get their cover from page 1 the first time they are opened.
      if (!book.has_cover) {
        renderCover(doc)
          .then((jpeg) => api.setCover(book.id, jpeg))
          .then(() => library.changed())
          .catch((e) => console.warn('could not make a cover for this PDF', e))
      }
    })().catch((e) => {
      status = 'error'
      error = errorMessage(e)
    })
  })

  onDestroy(() => {
    window.removeEventListener('keydown', onKey)
    window.removeEventListener('mouseup', gestures.mouseup)
    flush()
    searchRun++
    closed = true
    wanted = []
    drawing?.cancel()
    for (const p of new Set([...[...drawn.values()].map((d) => d.page), ...layers.keys(), ...stale.keys()])) release(p)
    doc?.loadingTask.destroy()
  })
</script>

{#snippet outlineItems(items: OutlineItem[], depth: number)}
  <ul style:--depth={depth}>
    {#each items as item, i (i)}
      <li>
        <button class="entry" onclick={() => goToDest(item.dest)}>{item.title || tr('Untitled')}</button>
        {#if item.items?.length}{@render outlineItems(item.items, depth + 1)}{/if}
      </li>
    {/each}
  </ul>
{/snippet}

<div
  class="reader"
  role="dialog"
  aria-modal="true"
  aria-label={tr('Reading {title}', { title })}
  in:rise={{ y: 0, scale: 0.985, duration: 320 }}
  style:--r-bg={theme.dark ? theme.bg : theme.chrome}
  style:--r-fg={theme.fg}
  style:--r-link={theme.link}
  style:--r-chrome={theme.chrome}
  style:--r-border={theme.chromeBorder}
  style:--r-muted={theme.muted}
  style:--r-hover={theme.dark ? 'rgb(255 255 255 / 0.06)' : 'rgb(0 0 0 / 0.05)'}
  style:--page-filter={filter}
  style:--page-layer={filter === 'none' ? 'auto' : 'filter'}
  style:--paper={PAGE_COLORS[s.pdfColor].paper}
>
  <header class:hidden={!barsVisible}>
    <button class="icon" onclick={onclose} title={tr('Back to the library (Esc)')} aria-label={tr('Back to the library')}
      ><Icon name="chevronLeft" size={20} /></button
    >
    <div class="heading">
      <span class="title">{title}</span>
      {#if count}<span class="sub">{tr('Page {current} of {count}', { current: current + 1, count })}</span>{/if}
    </div>
    <div class="zoom" role="group" aria-label={tr('Zoom')}>
      <button class="icon" onclick={() => zoomStep(-1)} title={tr('Zoom out (Ctrl −)')} aria-label={tr('Zoom out')}><Icon name="minus" size={16} /></button>
      <span class="zoom-value">{Math.round(zoom * 100)}%</span>
      <button class="icon" onclick={() => zoomStep(1)} title={tr('Zoom in (Ctrl +)')} aria-label={tr('Zoom in')}><Icon name="plus" size={16} /></button>
    </div>
    <button
      class="icon bookmark"
      class:marked={!!pageBookmark}
      onclick={toggleBookmark}
      disabled={status !== 'ready'}
      title={pageBookmark ? tr('Remove bookmark (B)') : tr('Bookmark this page (B)')}
      aria-label={pageBookmark ? tr('Remove bookmark') : tr('Bookmark this page')}
      aria-pressed={!!pageBookmark}><Icon name="bookmark" size={18} filled={!!pageBookmark} /></button
    >
    <button class="icon" class:on={notes.marking} onclick={markArea} disabled={status !== 'ready'} title={tr('Mark an area (S)')} aria-label={tr('Mark an area')} aria-pressed={notes.marking}
      ><Icon name="area" size={18} /></button
    >
    <button class="icon" class:on={panel === 'notes'} onclick={() => togglePanel('notes')} title={tr('Highlights and bookmarks (N)')} aria-label={tr('Highlights and bookmarks')}
      ><Icon name="quote" size={18} /></button
    >
    <button class="icon" class:on={panel === 'outline'} onclick={() => (panel = panel === 'outline' ? null : 'outline')} title={tr('Contents (T)')} aria-label={tr('Contents')}
      ><Icon name="menu" size={18} /></button
    >
    <button class="icon" class:on={panel === 'search'} onclick={() => (panel = panel === 'search' ? null : 'search')} title={tr('Search (Ctrl+F)')} aria-label={tr('Search in document')}
      ><Icon name="search" size={18} /></button
    >
    <button class="icon" class:on={panel === 'ambience'} class:playing={ambience.playing} onclick={() => (panel = panel === 'ambience' ? null : 'ambience')} title={tr('Ambience (M)')} aria-label={tr('Ambience')}
      ><Icon name="sound" size={18} /></button
    >
    <button class="icon" class:on={panel === 'view'} onclick={() => (panel = panel === 'view' ? null : 'view')} title={tr('View settings (A)')} aria-label={tr('View settings')}
      ><Icon name="settings" size={18} /></button
    >
  </header>

  <div class="stage" bind:this={stage}>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="scroller"
      bind:this={scroller}
      bind:clientWidth={viewWidth}
      bind:clientHeight={viewHeight}
      onscroll={() => {
        if (!scroller) return
        scrollTop = scroller.scrollTop
        saveAnchor()
        notes.moved()
      }}
      onwheel={gestures.wheel}
      onpointerup={onPointerUp}
      ondblclick={openPicture}
      onpointermove={onGuideMove}
    >
      {#if status === 'loading'}
        <p class="message">{tr('Opening PDF…')}</p>
      {:else if status === 'error'}
        <div class="message">
          <p class="error">{tr('This PDF could not be opened.')}</p>
          <p>{error}</p>
          <button onclick={onclose}>{tr('Back to the library')}</button>
        </div>
      {:else}
        <div class="column" class:joined={gap === 0} style:height="{totalHeight}px">
          {#each sizes as size, p (p)}
            <div
              class="page"
              data-page={p}
              style:top="{tops[p]}px"
              style:width="{size.w * scales[p]}px"
              style:height="{heights[p]}px"
              aria-label={tr('Page {p}', { p: p + 1 })}
            >
              {#if notes.byPage.has(p) || notes.pending(p).length}<PageMarks marks={notes.byPage.get(p) ?? []} pending={notes.pending(p)} />{/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <ChapterCard {chapters} {atEnd} />
    {#if s.guide && guide && status === 'ready' && !panel}
      <div class="guide-wrap" aria-hidden="true">
        <div class="guide" style:top="{guide.y - guide.height / 2}px" style:height="{guide.height}px" style:left="{guide.left}px" style:width="{guide.width}px"></div>
      </div>
    {/if}
    {#if picture}<ImageViewer src={picture.src} alt={picture.alt} onclose={closePicture} />{/if}

    {#if notes.marking}<AreaPicker pages={scroller} onpick={(c) => notes.picked(c)} />{/if}

    {#if panel && status === 'ready'}
      <aside class="panel" aria-label={tr(PANEL_LABEL[panel])}>
        {#if panel === 'outline'}
          <h3>{tr('Contents')}</h3>
          {#if outline.length}
            {@render outlineItems(outline, 0)}
          {:else}
            <p class="muted-text">{tr('This PDF has no table of contents.')}</p>
          {/if}
        {:else if panel === 'notes'}
          <h3>{tr('Notes')}</h3>
          <NotesPanel
            annotations={notes.annotations}
            ongo={goToAnnotation}
            ondelete={(a) => notes.remove(a)}
            oncopyall={() => notes.copyAll()}
            hint={tr('Select text to highlight it, or mark an area of the page with the button at the top.')}
          />
        {:else if panel === 'ambience'}
          <h3>{tr('Ambience')}</h3>
          <AmbiencePanel compact />
        {:else if panel === 'search'}
          <h3>{tr('Search')}</h3>
          <form onsubmit={search}>
            <!-- svelte-ignore a11y_autofocus -->
            <input type="search" placeholder={tr('Search in this document')} bind:value={query} autofocus />
            <button type="submit" disabled={query.trim().length < 2}>{tr('Search')}</button>
          </form>
          {#if searching}<div class="bar"><div style:width="{searchProgress * 100}%"></div></div>{/if}
          {#if !searching && highlightQuery.length >= 2}
            <p class="muted-text">{results.length ? trn(results.length, '{found} match', '{found} matches', { found: `${results.length}${results.length >= 300 ? '+' : ''}` }) : tr('No matches.')}</p>
          {/if}
          {#each results as r, i (i)}
            <button class="hit-row" onclick={() => goToPage(r.page)}>
              <span class="hit-page">{tr('Page {page}', { page: r.page + 1 })}</span>
              <span>{r.snippet}</span>
            </button>
          {/each}
        {:else}
          <h3>{tr('View settings')}</h3>
          <PdfSettings {fit} onfit={(mode) => zoomTo(mode)} />
        {/if}
      </aside>
    {/if}
  </div>

  <footer class:hidden={!barsVisible}>
    <form class="goto" onsubmit={jump}>
      <span>{tr('Page')}</span>
      <input inputmode="numeric" placeholder={String(current + 1)} bind:value={pageInput} bind:this={pageField} aria-label={tr('Go to page')} />
      <span>{tr('of {count}', { count })}</span>
    </form>
    <input
      type="range"
      min="0"
      max={Math.max(0, count - 1)}
      value={current}
      use:rangeFill={[current, count]}
      onchange={(e) => goToPage(Number(e.currentTarget.value))}
      disabled={status !== 'ready'}
      aria-label={tr('Position in document')}
    />
    <span class="meta">{count > 1 ? Math.round((current / (count - 1)) * 100) : 100}%</span>
  </footer>

  <PageNotesLayer {notes} oncopy={copySelection} ondefine={selectedWord ? define : undefined} />
  {#if defining}
    {#key defining.word}
      <DictionaryCard
        word={defining.word}
        x={defining.x}
        y={defining.y}
        online={ui.value.onlineWords}
        bookLanguage={book.metadata.language}
        onclose={() => (defining = null)}
      />
    {/key}
  {/if}
</div>

<style>
  .reader {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: flex;
    flex-direction: column;
    background: var(--r-bg);
    color: var(--r-fg);
  }

  header,
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    background: var(--r-chrome);
    transition:
      margin 160ms ease,
      opacity 160ms ease;
    z-index: 2;
  }

  header {
    border-bottom: 1px solid var(--r-border);
  }

  footer {
    border-top: 1px solid var(--r-border);
  }

  header.hidden {
    margin-top: -49px;
    opacity: 0;
    pointer-events: none;
  }

  footer.hidden {
    margin-bottom: -45px;
    opacity: 0;
    pointer-events: none;
  }

  .icon {
    display: grid;
    place-items: center;
    min-width: 36px;
    height: 36px;
    border: none;
    background: transparent;
    color: var(--r-fg);
    border-radius: 8px;
  }

  .icon:hover:not(:disabled),
  .icon.on {
    background: var(--r-hover);
  }

  .bookmark.marked {
    color: var(--r-link);
  }

  .heading {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
  }

  .title {
    max-width: 100%;
    font-family: var(--serif);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sub {
    font-size: 12px;
    color: var(--r-muted);
    font-variant-numeric: tabular-nums;
  }

  .icon.playing {
    color: var(--r-link);
  }

  .zoom {
    display: flex;
    align-items: center;
    margin-right: 6px;
    border: 1px solid var(--r-border);
    border-radius: 10px;
  }

  .zoom .icon {
    min-width: 30px;
    height: 30px;
  }

  .zoom-value {
    min-width: 46px;
    text-align: center;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .stage {
    position: relative;
    flex: 1;
    display: flex;
    min-height: 0;
  }

  .scroller {
    position: relative;
    flex: 1;
    overflow: auto;
    /* The reader keeps the place itself. */
    overflow-anchor: none;
  }

  .column {
    position: relative;
    min-width: 100%;
  }

  .page {
    position: absolute;
    left: 50%;
    translate: -50% 0;
    background: var(--paper);
    box-shadow: 0 2px 14px rgb(0 0 0 / 0.25);
    overflow: hidden;
    isolation: isolate;
  }

  /* One after another, as a single long page. */
  .joined .page {
    box-shadow: none;
  }

  .page :global(canvas) {
    position: absolute;
    left: 0;
    display: block;
    filter: var(--page-filter);
    /* Its own layer, so that the filter is not worked out again on every scroll. */
    will-change: var(--page-layer);
  }

  .page :global(canvas.stale) {
    z-index: -1;
  }

  .page :global(.textLayer) {
    position: absolute;
    inset: 0;
    overflow: clip;
    line-height: 1;
    text-size-adjust: none;
    forced-color-adjust: none;
    transform-origin: 0 0;
    z-index: 1;
  }

  .page :global(.textLayer span),
  .page :global(.textLayer br) {
    color: transparent;
    position: absolute;
    white-space: pre;
    cursor: text;
    transform-origin: 0% 0%;
  }

  .page :global(.textLayer > :not(.markedContent)),
  .page :global(.textLayer .markedContent span:not(.markedContent)) {
    --font-height: 0;
    font-size: calc(var(--total-scale-factor) * var(--font-height));
    --scale-x: 1;
    --rotate: 0deg;
    transform: rotate(var(--rotate)) scaleX(var(--scale-x));
  }

  .page :global(.textLayer .markedContent) {
    display: contents;
  }

  .page :global(.textLayer ::selection) {
    background: color-mix(in srgb, var(--r-link) 35%, transparent);
  }

  .page :global(.textLayer .hit) {
    background: rgb(244 207 61 / 0.45);
    border-radius: 2px;
  }

  .message {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    color: var(--r-muted);
    text-align: center;
  }

  .message .error {
    color: var(--danger);
  }

  .panel {
    width: 320px;
    flex-shrink: 0;
    overflow-y: auto;
    padding: 14px 16px 24px;
    background: var(--r-chrome);
    border-left: 1px solid var(--r-border);
  }

  h3 {
    font-size: 15px;
    margin: 0 0 12px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .entry {
    display: block;
    width: 100%;
    padding: 7px 10px 7px calc(10px + var(--depth) * 16px);
    border: none;
    border-radius: 6px;
    background: none;
    color: inherit;
    text-align: left;
  }

  .entry:hover,
  .hit-row:hover {
    background: var(--r-hover);
  }

  form {
    display: flex;
    gap: 6px;
    margin-bottom: 10px;
  }

  form input {
    flex: 1;
    min-width: 0;
    background: var(--r-bg);
    color: var(--r-fg);
    border-color: var(--r-border);
  }

  form button {
    background: var(--r-bg);
    color: var(--r-fg);
    border-color: var(--r-border);
  }

  .bar {
    height: 3px;
    margin-bottom: 8px;
    background: var(--r-border);
  }

  .bar div {
    height: 100%;
    background: var(--r-link);
  }

  .hit-row {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 100%;
    padding: 7px 8px;
    border: none;
    border-radius: 8px;
    background: none;
    color: inherit;
    text-align: left;
    font-size: 13px;
    line-height: 1.4;
  }

  .hit-page {
    font-size: 11px;
    font-weight: 600;
    color: var(--r-link);
  }

  .muted-text {
    color: var(--r-muted);
    font-size: 13px;
  }

  .goto {
    margin: 0;
    align-items: center;
    font-size: 12px;
    color: var(--r-muted);
    white-space: nowrap;
  }

  .goto input {
    width: 52px;
    flex: none;
    padding: 3px 6px;
    text-align: center;
  }

  footer input[type='range'] {
    flex: 1;
  }

  .meta {
    min-width: 44px;
    text-align: right;
    font-size: 12px;
    color: var(--r-muted);
    font-variant-numeric: tabular-nums;
  }

  .guide-wrap {
    position: absolute;
    inset: 0;
    z-index: 4;
    overflow: hidden;
    pointer-events: none;
  }

  .guide {
    position: absolute;
    border-radius: 4px;
    border: 1px solid color-mix(in srgb, var(--accent) 55%, transparent);
    box-shadow: 0 0 0 100vmax rgb(0 0 0 / 0.38);
    transition: top 90ms linear;
  }

  @media (prefers-reduced-motion: reduce) {
    .guide {
      transition: none;
    }
  }
</style>
