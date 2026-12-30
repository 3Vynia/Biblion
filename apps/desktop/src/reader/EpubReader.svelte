<script lang="ts">
  // EPUB / MOBI / AZW3 / FB2 reader, and of text documents (TXT, DOCX, ODT,
  // RTF), which arrive as EPUB. Built on foliate-js. The book file is
  // fetched from the `book://` scheme; the position is saved as an EPUB CFI.
  import ImageViewer from './ImageViewer.svelte'
  import { lineAcross, lineInDoc, nextLine, probes, type Line } from './readingGuide'
  import { edgeWidth, readerGestures } from '../lib/gestures'
  import { i18n, msg, tr } from '../lib/i18n.svelte'
  import { onDestroy, onMount, untrack } from 'svelte'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { api, bookUrl, errorMessage } from '../lib/api'
  import type { Annotation, Book, NewAnnotation } from '../lib/types'
  import { isDocument } from '../lib/format'
  import Icon from '../components/Icon.svelte'
  import { confirm } from '../lib/dialog.svelte'
  import { DEFAULT_HIGHLIGHT, HIGHLIGHT_COLORS, annotationsToMarkdown, highlightValue, type HighlightColor } from '../lib/highlights'
  import SelectionMenu from './SelectionMenu.svelte'
  import AnnotationCard from './AnnotationCard.svelte'
  import NotesPanel from './NotesPanel.svelte'
  import DictionaryCard from './DictionaryCard.svelte'
  import { wordFromSelection } from '../lib/dictionary'
  import { ui } from '../lib/uiSettings.svelte'
  import AmbiencePanel from '../components/AmbiencePanel.svelte'
  import { ambience } from '../lib/ambience/store.svelte'
  import { AUTO_SECONDS, AUTO_SPEED, DEFAULT_SETTINGS, FONT_SIZE, formatMinutes, lightFilter, themeOf, readerCss, rendererAttributes } from './readerSettings'
  import { readerSettings } from './settingsStore.svelte'
  import { ms, rise } from '../lib/motion'
  import { fly } from 'svelte/transition'
  import TocPanel, { type TocItem } from './TocPanel.svelte'
  import SearchPanel from './SearchPanel.svelte'
  import SettingsPanel from './SettingsPanel.svelte'
  import NarratorBar from './NarratorBar.svelte'
  import VoicePanel from './VoicePanel.svelte'
  import { narrator, type Reading } from '../lib/narrator/narrator.svelte'
  import { speakerFor } from '../lib/narrator/catalog'
  import { voiceLanguage } from '../lib/narrator/settings'
  import { ChapterText } from '../lib/narrator/text'
  import { voices } from '../lib/narrator/voices.svelte'
  import { rangeFill } from '../lib/rangeFill'
  import { readingLog, trackReading } from '../lib/readingLog'
  import { handleGlobalKey, plain, typing } from '../lib/shortcuts.svelte'

  interface Props {
    book: Book
    /** Open at this position (e.g. a highlight) instead of the saved one. */
    startAt?: string
    onclose: () => void
  }

  let { book, startAt, onclose }: Props = $props()


  const SAVE_DELAY_MS = 1000
  /** Treat the book as finished from this fraction on. */
  const FINISHED_AT = 0.995
  /** Share of the page width that turns pages when clicked (each side). */
  const TAP_ZONE = 0.25

  type Panel = 'toc' | 'search' | 'notes' | 'ambience' | 'voice' | 'settings' | null

  // foliate-js elements are untyped custom elements.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  let view: any = $state.raw(null)
  let host: HTMLDivElement
  let footnoteHost = $state<HTMLDivElement>()
  let bookWidth = $state(0)
  let bookHeight = $state(0)
  let status = $state<'loading' | 'ready' | 'error'>('loading')
  let error = $state('')
  // The reader is recreated for each book, so the initial value is enough.
  let fraction = $state(untrack(() => book.progress?.percent ?? 0))

  /** The book's own last page, told at each move: reading by itself stops there. */
  let edges = $state({ end: false, start: false })
  const atEnd = $derived(status === 'ready' && (edges.end || fraction >= FINISHED_AT))
  let sliderValue = $state<number | null>(null)
  let chapter = $state('')
  let tocHref = $state<string | null>(null)
  let page = $state<{ current: number; total: number } | null>(null)
  let minutesLeft = $state<number | null>(null)
  let toc = $state<TocItem[]>([])
  let panel = $state<Panel>(null)
  const PANEL_LABEL = { toc: msg('Contents'), search: msg('Search'), notes: msg('Notes'), ambience: msg('Ambience'), voice: msg('Read aloud'), settings: msg('Reading settings') }
  let barsVisible = $state(true)
  let positionSlider = $state<HTMLInputElement>()
  let footnote = $state<{ visible: boolean; type: string | null }>({ visible: false, type: null })

  // ── Highlights and bookmarks ─────────────────────────────────────────
  let annotations = $state<Annotation[]>([])
  /** Section index of each highlight, to redraw it when its section loads. */
  const sectionOf = new Map<string, number>()
  let selection = $state<{ x: number; y: number; range: Range; index: number } | null>(null)
  let card = $state<{ annotation: Annotation; x: number; y: number; editing: boolean } | null>(null)
  let defining = $state<{ word: string; x: number; y: number } | null>(null)
  const selectedWord = $derived(selection ? wordFromSelection(selection.range.toString()) : null)

  function define() {
    if (!selection || !selectedWord) return
    defining = { word: selectedWord, x: selection.x, y: selection.y }
    clearSelection()
  }
  /** CFI range of the page on screen, for the bookmark button. */
  let pageCfi = $state<string | null>(null)
  let pageText = ''
  let lastAnnotationClick = 0
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  let Overlayer: any = null
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  let CFI: any = null

  const pageBookmark = $derived.by(() => {
    if (!pageCfi || !CFI) return undefined
    const start = CFI.collapse(pageCfi)
    const end = CFI.collapse(pageCfi, true)
    return annotations.find(
      (a) => a.kind === 'bookmark' && CFI.compare(a.locator, start) >= 0 && CFI.compare(a.locator, end) <= 0,
    )
  })

  /** Reading order: position in the book, then exact place on the page. */
  function inReadingOrder(list: Annotation[]): Annotation[] {
    return [...list].sort((p, q) => p.percent - q.percent || (CFI ? CFI.compare(p.locator, q.locator) : p.id - q.id))
  }

  async function drawHighlight(a: Annotation) {
    try {
      const result = await view.addAnnotation({ value: a.locator })
      if (result) sectionOf.set(a.locator, result.index)
    } catch (e) {
      console.warn('could not place a highlight', e)
    }
  }

  function onDrawAnnotation(e: CustomEvent) {
    const a = annotations.find((x) => x.locator === e.detail.annotation.value)
    e.detail.draw(Overlayer.highlight, { color: highlightValue(a?.color) })
  }

  function onCreateOverlay(e: CustomEvent) {
    const index = e.detail.index
    for (const a of annotations) if (a.kind === 'highlight' && sectionOf.get(a.locator) === index) drawHighlight(a)
  }

  /** Window coordinates of a range inside one of the book's iframes. */
  function windowRect(range: Range) {
    const r = range.getBoundingClientRect()
    const frame = range.startContainer.ownerDocument?.defaultView?.frameElement?.getBoundingClientRect()
    return { left: (frame?.left ?? 0) + r.left, top: (frame?.top ?? 0) + r.top, width: r.width, height: r.height }
  }

  function onShowAnnotation(e: CustomEvent) {
    lastAnnotationClick = Date.now()
    const a = annotations.find((x) => x.locator === e.detail.value)
    if (!a) return
    const r = windowRect(e.detail.range)
    selection = null
    card = { annotation: a, x: r.left + r.width / 2, y: r.top, editing: false }
  }

  function checkSelection(doc: Document, index: number) {
    const sel = doc.getSelection()
    if (!sel || sel.isCollapsed || !sel.toString().trim()) {
      selection = null
      return
    }
    const range = sel.getRangeAt(0)
    const r = windowRect(range)
    card = null
    selection = { x: r.left + r.width / 2, y: r.top, range, index }
  }

  function clearSelection() {
    selection?.range.startContainer.ownerDocument?.getSelection()?.removeAllRanges()
    selection = null
  }

  async function createHighlight(color: HighlightColor, withNote = false) {
    if (!selection) return
    const { range, index, x, y } = selection
    const text = range.toString().trim()
    const draft: NewAnnotation = {
      book_id: book.id,
      kind: 'highlight',
      locator: view.getCFI(index, range),
      text,
      note: null,
      color,
      chapter: chapter || null,
      percent: fraction,
    }
    clearSelection()
    try {
      const id = await api.addAnnotation(draft)
      const a: Annotation = { ...draft, id, created_at: Date.now() / 1000, updated_at: Date.now() / 1000 }
      annotations = inReadingOrder([...annotations, a])
      await drawHighlight(a)
      if (withNote) card = { annotation: a, x, y, editing: true }
    } catch (e) {
      console.error('could not save the highlight', e)
    }
  }

  async function copySelection() {
    if (!selection) return
    await navigator.clipboard?.writeText(selection.range.toString()).catch(() => {})
    clearSelection()
  }

  function replace(a: Annotation) {
    annotations = annotations.map((x) => (x.id === a.id ? a : x))
    if (card?.annotation.id === a.id) card = { ...card, annotation: a }
  }

  async function recolor(a: Annotation, color: HighlightColor) {
    if (a.color === color) return
    const ok = await confirm({
      title: tr('Change this highlight to {color}?', { color: tr(HIGHLIGHT_COLORS[color].label).toLowerCase() }),
      message: tr('Its note and place in the book stay the same.'),
      confirmLabel: tr('Change colour'),
    })
    if (!ok) return
    await api.updateAnnotation(a.id, null, color)
    replace({ ...a, color })
    view.addAnnotation({ value: a.locator }) // redraws with the new colour
  }

  async function saveNote(a: Annotation, note: string) {
    await api.updateAnnotation(a.id, note, null)
    replace({ ...a, note: note || null })
  }

  async function deleteAnnotation(a: Annotation) {
    const isBookmark = a.kind === 'bookmark'
    const ok = await confirm({
      title: isBookmark ? tr('Remove this bookmark?') : tr('Delete this highlight?'),
      message: isBookmark
        ? `${a.chapter ?? tr('This page')} · ${Math.round(a.percent * 100)}%`
        : `“${a.text.length > 140 ? a.text.slice(0, 140) + '…' : a.text}”${a.note ? '\n' + tr('Its note will be deleted too.') : ''}\n${tr("This can't be undone.")}`,
      confirmLabel: isBookmark ? tr('Remove bookmark') : tr('Delete highlight'),
      danger: true,
    })
    if (!ok) return
    await api.deleteAnnotation(a.id)
    annotations = annotations.filter((x) => x.id !== a.id)
    if (card?.annotation.id === a.id) card = null
    if (!isBookmark) view.deleteAnnotation({ value: a.locator })
  }

  async function toggleBookmark() {
    if (pageBookmark) return deleteAnnotation(pageBookmark)
    if (!pageCfi || !CFI) return
    const draft: NewAnnotation = {
      book_id: book.id,
      kind: 'bookmark',
      locator: CFI.collapse(pageCfi),
      text: pageText,
      note: null,
      color: null,
      chapter: chapter || null,
      percent: fraction,
    }
    const id = await api.addAnnotation(draft)
    annotations = inReadingOrder([...annotations, { ...draft, id, created_at: Date.now() / 1000, updated_at: Date.now() / 1000 }])
  }

  function goToAnnotation(a: Annotation) {
    panel = null
    view.goTo(a.locator)?.catch?.((e: unknown) => console.error('navigation failed', e))
  }

  async function copyAllNotes() {
    const md = annotationsToMarkdown(title, book.metadata.authors, annotations)
    await navigator.clipboard?.writeText(md).catch(() => {})
  }

  let pending: { cfi: string; fraction: number; end: boolean } | null = null
  let saveTimer: ReturnType<typeof setTimeout> | undefined

  const title = $derived(book.metadata.title ?? book.path.split('/').pop() ?? '')
  const settings = $derived(readerSettings.value)
  const theme = $derived(themeOf(settings.theme, settings))

  // Apply layout and typography whenever the settings change.
  $effect(() => {
    const s = settings
    const width = bookWidth
    if (status !== 'ready' || !view?.renderer) return
    const attrs = rendererAttributes(s, width)
    for (const [name, value] of Object.entries(attrs)) view.renderer.setAttribute(name, value)
    if (!('animated' in attrs)) view.renderer.removeAttribute('animated')
    view.renderer.setStyles?.(readerCss(s))
  })

  // The time, for the bar under the page.
  let clock = $state(new Date())
  $effect(() => {
    if (!settings.showClock) return
    const t = setInterval(() => (clock = new Date()), 20_000)
    return () => clearInterval(t)
  })

  function flushProgress() {
    clearTimeout(saveTimer)
    if (!pending) return
    const { cfi, fraction: f, end } = pending
    pending = null
    // The last screen is the end, though its start is a little before 100%.
    const done = end || f >= FINISHED_AT
    api.setProgress(book.id, cfi, done ? 1 : f, done).catch((e) => console.error('saving progress failed', e))
  }

  function onRelocate(e: CustomEvent) {
    const d = e.detail ?? {}
    if (typeof d.fraction === 'number') fraction = d.fraction
    // Kept apart: this may run inside an effect, which must not read what it writes.
    const atLast = !!view?.renderer?.atEnd && (view?.renderer?.pages ?? 0) > 2
    edges = { end: atLast, start: !!view?.renderer?.atStart }
    chapter = d.tocItem?.label?.trim() ?? ''
    tocHref = d.tocItem?.href ?? null
    // Screens of this chapter, as they are turned: the engine keeps a blank
    // page before and after each one. A book that scrolls has no screens.
    const r = view?.renderer
    page = r && !r.scrolled && r.pages > 2 ? { current: Math.min(Math.max(r.page, 1), r.pages - 2), total: r.pages - 2 } : null
    minutesLeft = typeof d.time?.section === 'number' ? d.time.section : null
    // A new page (not the first one shown): the ambience may answer.
    if (pageCfi && d.cfi && d.cfi !== pageCfi) {
      ambience.pageTurned()
      readingLog.pageTurned()
    }
    pageCfi = d.cfi ?? null
    narratorMoved()
    pageText = (d.range?.toString?.() ?? '').replace(/\s+/g, ' ').trim().slice(0, 160)
    selection = null
    card = null
    defining = null
    if (d.cfi) {
      pending = { cfi: d.cfi, fraction: typeof d.fraction === 'number' ? d.fraction : fraction, end: atLast }
      clearTimeout(saveTimer)
      saveTimer = setTimeout(flushProgress, SAVE_DELAY_MS)
    }
  }

  function go(target: string) {
    view?.goTo(target)?.catch?.((e: unknown) => console.error('navigation failed', e))
    panel = null
  }

  // ── Reading aloud ───────────────────────────────────────────────────
  const bookLanguage = $derived(voiceLanguage(book.metadata.language))
  const spoken = $derived(ui.value.voice.languages[book.id] ?? bookLanguage ?? voiceLanguage(i18n.locale) ?? 'en')
  /** The page goes with the voice, until the reader looks elsewhere. */
  let following = $state(true)
  /** The page is being turned for the voice. */
  let turning = false
  let voicePlace: Range | null = null
  /** Pages are made again when the room for them changes (or the type). */
  const RESIZE_MS = 600
  let resized = 0

  $effect(() => {
    void [bookWidth, bookHeight, settings]
    resized = performance.now()
    const timer = setTimeout(() => {
      if (untrack(() => following) && voicePlace && !onScreen(voicePlace)) void followVoice()
    }, RESIZE_MS)
    return () => clearTimeout(timer)
  })

  const section = () => view?.renderer?.getContents?.()[0] as { doc: Document; index: number } | undefined

  /** Whether the start of a range can be seen now. */
  function onScreen(range: Range): boolean {
    if (range.startContainer.ownerDocument !== section()?.doc) return false
    const rect = [...range.getClientRects()].find((r) => r.width > 0 && r.height > 0)
    const frame = range.startContainer.ownerDocument?.defaultView?.frameElement?.getBoundingClientRect()
    if (!rect || !frame) return false
    const page = host.getBoundingClientRect()
    const [x, y] = [frame.left + rect.left + 1, frame.top + rect.top]
    return x >= page.left && x < page.right && y >= page.top && y + rect.height <= page.bottom
  }

  async function followVoice() {
    if (!voicePlace) return
    following = true
    turning = true
    try {
      await view.renderer.scrollToAnchor(voicePlace)
    } finally {
      turning = false
    }
  }

  /** The one mark of the voice, kept and emptied rather than replaced. */
  let voiceMark: { win: Window & typeof globalThis; mark: Highlight } | null = null

  function mark(range: Range | null) {
    // Not every web view can mark text without touching the book.
    const win = (range ?? voicePlace)?.startContainer.ownerDocument?.defaultView as (Window & typeof globalThis) | null | undefined
    // Emptying the mark first makes WebKit repaint the sentence that was
    // marked; swapping in a new mark left the old ones painted on the page.
    voiceMark?.mark.clear()
    if (voiceMark && voiceMark.win !== win) {
      voiceMark.win.CSS?.highlights?.delete('biblion-voice')
      voiceMark = null
    }
    if (!win?.CSS?.highlights) return
    if (!range) {
      win.CSS.highlights.delete('biblion-voice')
      voiceMark = null
      return
    }
    if (!voiceMark) {
      voiceMark = { win, mark: new win.Highlight() }
      win.CSS.highlights.set('biblion-voice', voiceMark.mark)
    }
    voiceMark.mark.add(range)
  }

  /** The page changed: did the reader leave the voice behind? */
  function narratorMoved() {
    if (turning || performance.now() - resized < RESIZE_MS || !narrator.active || !voicePlace) return
    if (voicePlace.startContainer.ownerDocument !== section()?.doc) {
      // Another chapter: the voice comes along.
      if (narrator.status === 'playing') narrator.jump()
      else narrator.stop()
    } else following = onScreen(voicePlace)
  }

  function reading(): Reading {
    const chapterText = () => {
      const s = section()
      return s ? new ChapterText(s.doc, spoken) : null
    }
    return {
      title,
      authors: book.metadata.authors,
      lang: spoken,
      here: () => {
        const chapter = chapterText()
        return chapter && { chapter, start: view.lastLocation?.range ?? null }
      },
      async nextChapter() {
        const before = section()?.index
        turning = true
        try {
          await view.renderer.nextSection()
        } finally {
          turning = false
        }
        return section()?.index === before ? null : chapterText()
      },
      show(sentence, piece) {
        mark(sentence)
        voicePlace = piece ?? null
        if (!piece) following = true
        else if (onScreen(piece)) following = true
        else if (following) void followVoice()
      },
    }
  }

  async function listen(from?: Range) {
    clearSelection()
    if (!speakerFor(spoken, ui.value.voice.engine, await voices.load())) {
      panel = 'voice'
      barsVisible = true
      return
    }
    following = true
    await narrator.start(reading(), from)
  }

  function toggleListen() {
    if (narrator.active) narrator.stop()
    else void listen()
  }

  // Another language for this book: read again from the same sentence.
  $effect(() => {
    const lang = spoken
    untrack(() => {
      if (narrator.reading && narrator.reading.lang !== lang) void narrator.start(reading(), voicePlace ?? undefined)
    })
  })

  function togglePanel(p: Exclude<Panel, null>) {
    panel = panel === p ? null : p
    barsVisible = true
  }

  function onKey(e: KeyboardEvent) {
    if (picture) return // the picture viewer has the keys
    if (handleGlobalKey(e)) return
    if (status !== 'ready') return
    if (typing(e)) {
      if (e.key === 'Escape') panel = null
      return
    }
    const ctrl = e.ctrlKey || e.metaKey
    const letter = plain(e) ? e.key.toLowerCase() : ''
    if (ctrl && (e.key === '=' || e.key === '+')) fontStep(1)
    else if (ctrl && e.key === '-') fontStep(-1)
    else if (ctrl && e.key === '0') readerSettings.update({ fontSize: DEFAULT_SETTINGS.fontSize })
    else if (ctrl && e.key === 'f') togglePanel('search')
    else if (e.altKey && e.key === 'ArrowLeft') view.history.back()
    else if (e.altKey && e.key === 'ArrowRight') view.history.forward()
    else if (ctrl || e.altKey) return
    else if (e.key === ' ' && !e.shiftKey && narrator.active) narrator.toggle()
    else if (settings.guide && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) guideStep(e.key === 'ArrowDown' ? 1 : -1)
    else if (e.key === 'ArrowLeft' || e.key === 'PageUp' || (e.key === ' ' && e.shiftKey)) turnPage('left', e.repeat)
    else if (e.key === 'ArrowRight' || e.key === 'PageDown' || e.key === ' ') turnPage('right', e.repeat)
    else if (e.key === 'Home') view.goToFraction(0)
    else if (e.key === 'End') view.goToFraction(1)
    else if (e.key === '[') view.renderer.prevSection?.()
    else if (e.key === ']') view.renderer.nextSection?.()
    else if (letter === 't') togglePanel('toc')
    else if (letter === 'n') togglePanel('notes')
    else if (letter === 'a') togglePanel('settings')
    else if (letter === 'm') togglePanel('ambience')
    else if (letter === 'l') toggleListen()
    else if (letter === 'b') toggleBookmark()
    else if (letter === 'h') barsVisible = !barsVisible
    else if (letter === 'p') auto = !auto
    else if (letter === 'g') {
      barsVisible = true
      queueMicrotask(() => positionSlider?.focus())
    } else if (e.key === 'Escape') {
      if (defining) defining = null
      else if (card) card = null
      else if (selection) clearSelection()
      else if (footnote.visible) closeFootnote()
      else if (panel) panel = null
      else onclose()
    } else return
    e.preventDefault()
  }

  function fontStep(dir: 1 | -1) {
    const size = readerSettings.value.fontSize + dir * FONT_SIZE.step
    readerSettings.update({ fontSize: Math.min(FONT_SIZE.max, Math.max(FONT_SIZE.min, size)) })
  }


  const gestures = readerGestures({
    settings: () => ui.value.gestures,
    // A book that scrolls keeps doing so.
    turns: () => status === 'ready' && settings.flow === 'paginated',
    turn: (dir) => turnPage(dir < 0 ? 'left' : 'right'),
    step: (dir) => turnPage(dir < 0 ? 'back' : 'forward'),
    zoom: (dir) => status === 'ready' && fontStep(dir),
    close: () => onclose(),
  })

  /**
   * Every way of turning a page comes here (keys, clicks on the sides, the
   * wheel, the touchpad, swipes, reading by itself): one turn, one screen.
   * Left and right follow how the book is read; back and forward, its order.
   */
  type Way = 'left' | 'right' | 'back' | 'forward'
  let pageTurn: Promise<unknown> | null = null
  /** Turns asked while one goes on, each press its own. */
  const queued: Way[] = []
  const MAX_QUEUED = 16

  /** `held`: a key kept down repeats; those turns only go when nothing waits, so letting go stops at once. */
  function turnPage(way: Way, held = false) {
    if (status !== 'ready' || !view) return
    // The engine drops a turn asked while the last one, or the loading of the
    // next chapter, is still going on. They wait instead, so a quick press is
    // never lost.
    if (pageTurn) {
      if (!held && queued.length < MAX_QUEUED) queued.push(way)
      return
    }
    const move = way === 'left' ? view.goLeft() : way === 'right' ? view.goRight() : way === 'back' ? view.prev() : view.next()
    pageTurn = Promise.resolve(move)
      .catch(() => {})
      .finally(() => {
        pageTurn = null
        const next = queued.shift()
        if (next) turnPage(next)
      })
  }

  // ── Reading by itself ────────────────────────────────────────────────────
  // Pages turn every few seconds, or a book that scrolls moves slowly down. It
  // stops at the end of the book, and while a voice reads aloud.
  let auto = $state(false)
  const scrolled = $derived(settings.flow === 'scrolled')

  $effect(() => {
    if (!auto || status !== 'ready' || narrator.active) return
    if (scrolled) {
      // Small smooth steps look like one slow movement; at the end of a
      // chapter the next one follows.
      const STEP_MS = 250
      const distance = (settings.autoSpeed * STEP_MS) / 1000
      const timer = setInterval(() => {
        if (atEnd && view.renderer.viewSize - view.renderer.end <= 2) auto = false
        else view.renderer.next(distance)
      }, STEP_MS)
      return () => clearInterval(timer)
    }
    const timer = setInterval(() => {
      if (atEnd) auto = false
      else turnPage('forward')
    }, settings.autoSeconds * 1000)
    return () => clearInterval(timer)
  })

  function autoFaster(dir: 1 | -1) {
    if (scrolled) readerSettings.update({ autoSpeed: Math.min(AUTO_SPEED.max, Math.max(AUTO_SPEED.min, settings.autoSpeed + dir * AUTO_SPEED.step)) })
    else readerSettings.update({ autoSeconds: Math.min(AUTO_SECONDS.max, Math.max(AUTO_SECONDS.min, settings.autoSeconds - dir * AUTO_SECONDS.step)) })
  }

  // ── Reading guide ────────────────────────────────────────────────────────
  /** Where the band is, in the stage, and how tall: one line of the text under the pointer. */
  let guide = $state<{ y: number; height: number; left: number | null; width: number | null } | null>(null)

  /** Where the pointer was across the text, in the book's frame. */
  let guideX: number | null = null

  /** The book's frame and how to find a line in it, in the frame's own coordinates. */
  function guideFrame() {
    const doc = section()?.doc
    const frame = doc?.defaultView?.frameElement
    if (!doc || !frame || !host) return null
    const f = frame.getBoundingClientRect()
    const h = host.getBoundingClientRect()
    const left = h.left - f.left
    const x = guideX ?? left + h.width * 0.25
    const xs = probes(x, left, left + h.width)
    return { offset: f.top - h.top, offsetX: f.left - h.left, lineAt: (y: number) => lineAcross((px, py) => lineInDoc(doc, px, py), xs, y) }
  }

  function showGuide(line: Line, g: { offset: number; offsetX: number }) {
    const height = line.bottom - line.top + 8
    const sides = line.left !== undefined && line.right !== undefined
    guide = { y: g.offset + (line.top + line.bottom) / 2, height, left: sides ? g.offsetX + line.left! - 12 : null, width: sides ? line.right! - line.left! + 24 : null }
  }

  function onDocPointerMove(e: PointerEvent) {
    if (!settings.guide) return
    guideX = e.clientX
    const g = guideFrame()
    const line = g?.lineAt(e.clientY)
    if (g && line) showGuide(line, g)
  }

  /** The guide goes to the next line, or the one before. */
  function guideStep(dir: 1 | -1) {
    const g = guideFrame()
    if (!g) return
    const from = guide ? guide.y - g.offset : (host?.clientHeight ?? 600) / 2 - g.offset
    const line = nextLine(g.lineAt, from, dir)
    if (line) showGuide(line, g)
  }

  // ── Pictures ─────────────────────────────────────────────────────────────
  let picture = $state<{ src: string; alt: string } | null>(null)

  /** The picture under a click, if it is big enough to be worth a closer look. */
  function pictureAt(target: Element | null): { src: string; alt: string } | null {
    const el = target?.closest?.('img, image, svg') as Element | null
    if (!el) return null
    const box = el.getBoundingClientRect()
    if (box.width < 60 || box.height < 60) return null
    if (el instanceof HTMLImageElement || el.localName === 'img') {
      const img = el as HTMLImageElement
      return { src: img.currentSrc || img.src, alt: img.alt }
    }
    const image = el.localName === 'image' ? el : el.querySelector('image')
    const href = image?.getAttribute('href') ?? image?.getAttributeNS('http://www.w3.org/1999/xlink', 'href')
    return href ? { src: new URL(href, el.ownerDocument.baseURI).href, alt: '' } : null
  }

  function onDocDblClick(e: MouseEvent) {
    const found = pictureAt(e.target as Element | null)
    if (found) picture = found
  }

  /** Clicks inside the book: side zones turn pages, the centre toggles the bars, or opens a picture. */
  function onDocClick(e: MouseEvent) {
    const target = e.target as Element | null
    if (target?.closest?.('a[href]')) return
    const doc = (target as Node | null)?.ownerDocument
    if (doc?.getSelection()?.toString()) return
    const frame = doc?.defaultView?.frameElement
    if (!frame) return
    const x = frame.getBoundingClientRect().left + e.clientX
    // Let a click on a highlight (handled by foliate) win over page turning.
    setTimeout(() => {
      if (Date.now() - lastAnnotationClick < 80) return
      const bounds = host.getBoundingClientRect()
      const rel = (x - bounds.left) / bounds.width
      const edge = edgeWidth(ui.value.gestures.edges, TAP_ZONE)
      if (card || selection || defining) {
        card = null
        selection = null
        defining = null
      } else if (panel) panel = null
      else if (rel < edge) turnPage('left')
      else if (rel > 1 - edge) turnPage('right')
      else if (pictureAt(target)) picture = pictureAt(target)
      else barsVisible = !barsVisible
    }, 0)
  }

  function commitSlider() {
    if (sliderValue === null) return
    const f = sliderValue / 1000
    sliderValue = null
    view?.goToFraction(f)
  }

  // ── Footnotes ──────────────────────────────────────────────────────────
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  let footnoteHandler: any = null
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  let footnoteView: any = null

  function closeFootnote() {
    footnote = { visible: false, type: null }
    footnoteView?.close?.()
    footnoteView?.remove()
    footnoteView = null
  }

  async function setupFootnotes() {
    const { FootnoteHandler } = await import('../../vendor/foliate-js/footnotes.js')
    footnoteHandler = new FootnoteHandler()
    footnoteHandler.addEventListener('before-render', (e: CustomEvent) => {
      const v = e.detail.view
      v.addEventListener('link', (ev: CustomEvent) => {
        ev.preventDefault()
        closeFootnote()
        go(ev.detail.href)
      })
      v.addEventListener('external-link', onExternalLink)
    })
    footnoteHandler.addEventListener('render', (e: CustomEvent) => {
      const { view: v, type } = e.detail
      closeFootnote()
      footnoteView = v
      v.renderer.setAttribute('flow', 'scrolled')
      v.renderer.setAttribute('margin', '0px')
      v.renderer.setAttribute('gap', '5%')
      v.renderer.setStyles?.(readerCss({ ...settings, fontSize: Math.min(settings.fontSize, 120) }))
      footnoteHost?.replaceChildren(v)
      footnote = { visible: true, type }
    })
  }

  function onLink(e: CustomEvent) {
    // Footnote references open in a popup instead of jumping away.
    footnoteHandler?.handle(view.book, e)?.catch((err: unknown) => {
      console.warn('footnote failed, following the link instead', err)
      view.goTo(e.detail.href)
    })
  }

  function onExternalLink(e: CustomEvent) {
    e.preventDefault()
    const href: string = e.detail?.href_ ?? e.detail?.a?.href ?? ''
    if (/^(https?|mailto):/i.test(href)) openUrl(href).catch((err) => console.error('cannot open link', err))
  }

  // ── Loading ────────────────────────────────────────────────────────────

  async function load() {
    const [, , , overlayer, cfi] = await Promise.all([
      import('../../vendor/foliate-js/view.js'),
      readerSettings.load(),
      setupFootnotes(),
      import('../../vendor/foliate-js/overlayer.js'),
      import('../../vendor/foliate-js/epubcfi.js'),
    ])
    Overlayer = overlayer.Overlayer
    CFI = cfi
    const res = await fetch(bookUrl(book.id))
    if (!res.ok) throw new Error((await res.text()) || tr('HTTP {status}', { status: res.status }))
    const blob = await res.blob()
    const file = new File([blob], `book.${isDocument(book.format) ? 'epub' : book.format}`, { type: blob.type })

    view = document.createElement('foliate-view')
    view.addEventListener('relocate', onRelocate)
    view.addEventListener('link', onLink)
    view.addEventListener('external-link', onExternalLink)
    view.addEventListener('draw-annotation', onDrawAnnotation)
    view.addEventListener('create-overlay', onCreateOverlay)
    view.addEventListener('show-annotation', onShowAnnotation)
    // Key presses and clicks inside the book's iframes do not reach the window.
    view.addEventListener('load', (e: CustomEvent) => {
      const doc: Document | undefined = e.detail?.doc
      const index: number = e.detail?.index
      doc?.addEventListener('keydown', onKey)
      doc?.addEventListener('click', onDocClick)
      doc?.addEventListener('dblclick', onDocDblClick)
      doc?.addEventListener('pointermove', onDocPointerMove)
      doc?.addEventListener('wheel', gestures.wheel, { passive: false })
      doc?.addEventListener('mouseup', gestures.mouseup)
      doc?.addEventListener('pointerup', () => setTimeout(() => checkSelection(doc, index), 10))
    })
    host.append(view)
    await view.open(file)
    toc = view.book?.toc ?? []
    for (const [name, value] of Object.entries(rendererAttributes(settings, bookWidth))) view.renderer.setAttribute(name, value)
    view.renderer.setStyles?.(readerCss(settings))

    annotations = inReadingOrder(await api.bookAnnotations(book.id).catch(() => []))
    for (const a of annotations) if (a.kind === 'highlight') drawHighlight(a)

    const lastLocation = startAt || book.progress?.locator || undefined
    try {
      await view.init({ lastLocation, showTextStart: !lastLocation })
    } catch (e) {
      // A saved position that no longer resolves (e.g. the file changed).
      console.warn('could not restore position, starting from the beginning', e)
      await view.init({ showTextStart: true })
    }
    status = 'ready'
  }

  onMount(() => trackReading(book.id))
  // This book's own settings, if it has them, while it is open.
  onMount(() => {
    readerSettings.openBook(book.id)
    return () => readerSettings.openBook(null)
  })

  onMount(() => {
    window.addEventListener('keydown', onKey)
    window.addEventListener('mouseup', gestures.mouseup)
    ambience.bookOpened()
    load().catch((e) => {
      status = 'error'
      error = errorMessage(e)
    })
  })

  onDestroy(() => {
    narrator.stop()
    window.removeEventListener('keydown', onKey)
    window.removeEventListener('mouseup', gestures.mouseup)
    flushProgress()
    closeFootnote()
    view?.close?.()
    view?.remove()
  })
</script>

<div
  class="reader"
  role="dialog"
  aria-modal="true"
  aria-label={tr('Reading {title}', { title })}
  in:rise={{ y: 0, scale: 0.985, duration: 320 }}
  style:--r-bg={theme.bg}
  style:--r-fg={theme.fg}
  style:--r-link={theme.link}
  style:--r-chrome={theme.chrome}
  style:--r-border={theme.chromeBorder}
  style:--r-muted={theme.muted}
  style:--r-hover={theme.dark ? 'rgb(255 255 255 / 0.06)' : 'rgb(0 0 0 / 0.05)'}
  style:color-scheme={theme.dark ? 'dark' : 'light'}
  style:--overlayer-highlight-opacity={theme.dark ? 0.42 : 0.38}
  style:--overlayer-highlight-blend-mode={theme.dark ? 'screen' : 'multiply'}
>
  <header class:hidden={!barsVisible}>
    <button class="icon" onclick={onclose} title={tr('Back to the library (Esc)')} aria-label={tr('Back to the library')}
      ><Icon name="chevronLeft" size={20} /></button
    >
    <div class="heading">
      <span class="title">{title}</span>
      {#if chapter}<span class="chapter">{chapter}</span>{/if}
    </div>
    <button
      class="icon bookmark"
      class:marked={!!pageBookmark}
      onclick={toggleBookmark}
      disabled={status !== 'ready'}
      title={pageBookmark ? tr('Remove bookmark (B)') : tr('Bookmark this page (B)')}
      aria-label={pageBookmark ? tr('Remove bookmark') : tr('Bookmark this page')}
      aria-pressed={!!pageBookmark}
    >
      <Icon name="bookmark" size={18} filled={!!pageBookmark} />
    </button>
    <button class="icon" class:on={panel === 'toc'} onclick={() => togglePanel('toc')} title={tr('Contents (T)')} aria-label={tr('Contents')}
      ><Icon name="menu" size={18} /></button
    >
    <button
      class="icon"
      class:on={panel === 'notes'}
      onclick={() => togglePanel('notes')}
      title={tr('Highlights and bookmarks (N)')}
      aria-label={tr('Highlights and bookmarks')}><Icon name="quote" size={18} /></button
    >
    <button
      class="icon"
      class:on={panel === 'search'}
      onclick={() => togglePanel('search')}
      title={tr('Search in book (Ctrl+F)')}
      aria-label={tr('Search in book')}><Icon name="search" size={18} /></button
    >
    <button
      class="icon"
      class:on={narrator.active || panel === 'voice'}
      class:playing={narrator.status === 'playing'}
      onclick={toggleListen}
      disabled={status !== 'ready'}
      title={narrator.active ? tr('Stop reading aloud (L)') : tr('Read aloud (L)')}
      aria-label={tr('Read aloud')}
      aria-pressed={narrator.active}><Icon name="headphones" size={18} /></button
    >
    <button
      class="icon"
      class:on={panel === 'ambience'}
      class:playing={ambience.playing}
      onclick={() => togglePanel('ambience')}
      title={tr('Ambience (M)')}
      aria-label={tr('Ambience')}><Icon name="sound" size={18} /></button
    >
    <button
      class="icon"
      class:on={auto}
      onclick={() => (auto = !auto)}
      disabled={status !== 'ready'}
      title={auto ? tr('Stop (P)') : tr('Read by itself (P)')}
      aria-label={tr('Read by itself')}
      aria-pressed={auto}><Icon name="play" size={18} /></button
    >
    <button
      class="icon"
      class:on={panel === 'settings'}
      onclick={() => togglePanel('settings')}
      title={tr('Reading settings (A)')}
      aria-label={tr('Reading settings')}>Aa</button
    >
  </header>

  <div class="stage">
    <div class="book" onwheel={gestures.wheel} bind:this={host} bind:clientWidth={bookWidth} bind:clientHeight={bookHeight} style:filter={lightFilter(settings.warmth, settings.textBrightness)}>
      {#if status === 'loading'}
        <p class="message">{tr('Opening book…')}</p>
      {:else if status === 'error'}
        <div class="message">
          <p class="error">{tr('This book could not be opened.')}</p>
          <p>{error}</p>
          <button onclick={onclose}>{tr('Back to the library')}</button>
        </div>
      {/if}
    </div>

    {#if settings.guide && guide && status === 'ready' && !panel}
      <div class="guide-wrap" aria-hidden="true"><div class="guide" style:top="{guide.y - guide.height / 2}px" style:height="{guide.height}px" style:left={guide.left === null ? null : `${guide.left}px`} style:width={guide.width === null ? null : `${guide.width}px`} class:full={guide.left === null}></div></div>
    {/if}
    {#if auto}
      <div class="auto" role="group" aria-label={tr('Reading by itself')} transition:fly={{ y: 16, duration: ms(200) }}>
        <button class="icon" onclick={() => (auto = false)} title={tr('Stop (P)')} aria-label={tr('Stop reading by itself')}><Icon name="pause" size={16} /></button>
        <span class="auto-speed">{scrolled ? tr('Speed {n}', { n: settings.autoSpeed / 10 }) : tr('Every {n} s', { n: settings.autoSeconds })}</span>
        <button class="icon" onclick={() => autoFaster(-1)} aria-label={tr('Slower')}><Icon name="minus" size={16} /></button>
        <button class="icon" onclick={() => autoFaster(1)} aria-label={tr('Faster')}><Icon name="plus" size={16} /></button>
      </div>
    {/if}
    {#if picture}<ImageViewer src={picture.src} alt={picture.alt} onclose={() => (picture = null)} />{/if}

    {#if panel && status === 'ready'}
      <aside class="panel" aria-label={tr(PANEL_LABEL[panel])}>
        {#if panel === 'toc'}
          <h3>{tr('Contents')}</h3>
          <TocPanel {toc} currentHref={tocHref} ongo={go} />
        {:else if panel === 'notes'}
          <h3>{tr('Notes')}</h3>
          <NotesPanel {annotations} ongo={goToAnnotation} ondelete={deleteAnnotation} oncopyall={copyAllNotes} />
        {:else if panel === 'ambience'}
          <h3>{tr('Ambience')}</h3>
          <AmbiencePanel compact />
        {:else if panel === 'voice'}
          <h3>{tr('Read aloud')}</h3>
          <VoicePanel {book} {bookLanguage} lang={spoken} onstart={() => listen()} />
        {:else if panel === 'search'}
          <h3>{tr('Search')}</h3>
          <SearchPanel {view} ongo={(cfi) => view.goTo(cfi)} />
        {:else}
          <h3>{tr('Reading settings')}</h3>
          <SettingsPanel book={book.id} />
        {/if}
      </aside>
    {/if}

    <div class="footnote" class:visible={footnote.visible} role="dialog" aria-label={tr('Footnote')}>
      <div class="footnote-head">
        <span>{footnote.type === 'endnote' ? tr('Endnote') : footnote.type === 'definition' ? tr('Definition') : tr('Note')}</span>
        <button class="icon" onclick={closeFootnote} aria-label={tr('Close note')}>✕</button>
      </div>
      <div class="footnote-body" bind:this={footnoteHost}></div>
    </div>
  </div>

  {#if narrator.active || narrator.error}
    <NarratorBar {following} onfollow={followVoice} onhere={() => narrator.jump()} onsettings={() => togglePanel('voice')} settingsOpen={panel === 'voice'} />
  {/if}

  <footer class:hidden={!barsVisible}>
    <span class="meta">{page && settings.showPage ? tr('Page {current} of {total} in this chapter', { current: page.current, total: page.total }) : ''}{#if settings.showClock}<span class="clock">{clock.toLocaleTimeString(i18n.locale, { hour: '2-digit', minute: '2-digit' })}</span>{/if}</span>
    <input
      type="range"
      min="0"
      max="1000"
      step="1"
      value={sliderValue ?? Math.round(fraction * 1000)}
      use:rangeFill={sliderValue ?? Math.round(fraction * 1000)}
      oninput={(e) => (sliderValue = Number(e.currentTarget.value))}
      onchange={commitSlider}
      disabled={status !== 'ready'}
      aria-label={tr('Position in book')}
      bind:this={positionSlider}
    />
    <span class="meta right">
      {#if settings.showPercent || sliderValue !== null}{Math.round((sliderValue !== null ? sliderValue / 1000 : fraction) * 100)}%{/if}
      {#if settings.showTimeLeft && minutesLeft && sliderValue === null}
        {settings.showPercent ? '·' : ''} {tr('{time} left in chapter', { time: formatMinutes(minutesLeft) })}{/if}
    </span>
  </footer>

  {#if selection}
    <SelectionMenu
      x={selection.x}
      y={selection.y}
      onhighlight={(c) => createHighlight(c)}
      onnote={() => createHighlight(DEFAULT_HIGHLIGHT, true)}
      oncopy={copySelection}
      ondefine={selectedWord ? define : undefined}
      onlisten={() => selection && listen(selection.range.cloneRange())}
    />
  {/if}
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
  {#if card}
    {#key card.annotation.id}
      <AnnotationCard
        annotation={card.annotation}
        x={card.x}
        y={card.y}
        editing={card.editing}
        onrecolor={(c) => card && recolor(card.annotation, c)}
        onsavenote={(n) => (card ? saveNote(card.annotation, n) : undefined)}
        ondelete={() => card && deleteAnnotation(card.annotation)}
        onclose={() => (card = null)}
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
    gap: 10px;
    padding: 6px 12px;
    background: var(--r-chrome);
    transition:
      margin 160ms ease,
      opacity 160ms ease;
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
    margin-bottom: -41px;
    opacity: 0;
    pointer-events: none;
  }

  .icon {
    min-width: 36px;
    height: 36px;
    border: none;
    background: transparent;
    color: var(--r-fg);
    font-size: 17px;
    border-radius: 8px;
  }

  .icon {
    display: grid;
    place-items: center;
  }

  .icon:hover:not(:disabled),
  .icon.on {
    background: var(--r-hover);
  }

  .icon.playing {
    color: var(--r-link);
  }

  .bookmark.marked {
    color: var(--r-link);
  }

  .bookmark.marked :global(svg) {
    animation: drop 380ms var(--ease);
  }

  @keyframes drop {
    from {
      transform: translateY(-6px) scaleY(1.3);
    }
  }

  .heading {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
  }

  .title,
  .chapter {
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .title {
    font-family: var(--serif);
    font-weight: 600;
  }

  .chapter {
    font-size: 12px;
    color: var(--r-muted);
  }

  .stage {
    position: relative;
    flex: 1;
    display: flex;
    min-height: 0;
  }

  .book {
    position: relative;
    flex: 1;
    min-width: 0;
  }

  .book :global(foliate-view) {
    display: block;
    width: 100%;
    height: 100%;
  }

  .message {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 24px;
    color: var(--r-muted);
  }

  .message .error {
    color: var(--danger);
  }

  .panel {
    width: 340px;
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

  .footnote {
    position: absolute;
    left: 50%;
    bottom: 16px;
    width: min(560px, calc(100% - 32px));
    max-height: 45%;
    display: flex;
    flex-direction: column;
    transform: translate(-50%, 20px);
    opacity: 0;
    pointer-events: none;
    background: var(--r-bg);
    border: 1px solid var(--r-border);
    border-radius: 12px;
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.25);
    transition:
      opacity 140ms ease,
      transform 140ms ease;
  }

  .footnote.visible {
    opacity: 1;
    transform: translate(-50%, 0);
    pointer-events: auto;
  }

  .footnote-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 6px 0 16px;
    font-size: 12px;
    color: var(--r-muted);
  }

  .footnote-body {
    flex: 1;
    min-height: 120px;
  }

  .footnote-body :global(foliate-view) {
    display: block;
    width: 100%;
    height: 100%;
    min-height: 120px;
  }

  .meta {
    min-width: 110px;
    font-size: 12px;
    color: var(--r-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .clock {
    margin-left: 12px;
    color: var(--r-fg);
  }

  .meta.right {
    min-width: 200px;
    text-align: right;
  }

  input[type='range'] {
    flex: 1;
  }

  button:not(.icon) {
    background: var(--r-bg);
    color: var(--r-fg);
    border-color: var(--r-border);
  }

  .auto {
    position: absolute;
    left: 50%;
    bottom: 16px;
    translate: -50% 0;
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px 6px;
    border-radius: 999px;
    border: 1px solid var(--r-border);
    background: var(--r-chrome);
    color: var(--r-fg);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.25);
  }

  .auto-speed {
    min-width: 92px;
    text-align: center;
    font-size: 13px;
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
    border-radius: 6px;
    border: 1px solid color-mix(in srgb, var(--accent) 55%, transparent);
    box-shadow: 0 0 0 100vmax rgb(0 0 0 / 0.38);
    transition: top 90ms linear;
  }

  .guide.full {
    left: 0;
    right: 0;
    border-radius: 0;
    border-inline: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .guide {
      transition: none;
    }
  }
</style>
