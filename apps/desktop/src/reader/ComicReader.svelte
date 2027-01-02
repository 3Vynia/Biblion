<script lang="ts">
  // Comic reader (CBZ, CBR, CB7, CBT), and of scanned books (DjVu). Pages load as images from the `comic://` scheme; the
  // position is saved as "page:N".
  import { edgeWidth, readerGestures } from '../lib/gestures'
  import { ui } from '../lib/uiSettings.svelte'
  import { msg, tr } from '../lib/i18n.svelte'
  import { onDestroy, onMount, tick, untrack } from 'svelte'
  import { fly } from 'svelte/transition'
  import Icon from '../components/Icon.svelte'
  import { api, comicPageUrl, errorMessage } from '../lib/api'
  import { isComic } from '../lib/format'
  import { Chapters } from './chapters.svelte'
  import ChapterCard from './ChapterCard.svelte'
  import { ms, rise } from '../lib/motion'
  import type { Annotation, Book } from '../lib/types'
  import AreaPicker, { pagePoint } from './AreaPicker.svelte'
  import NotesPanel from './NotesPanel.svelte'
  import { placeOf } from './pageMarks'
  import PageMarks from './PageMarks.svelte'
  import { PageNotes } from './pageNotes.svelte'
  import PageNotesLayer from './PageNotesLayer.svelte'
  import { pageLocator, spreadOf, spreads, wantsDouble } from './comicLayout'
  import { pagedSettings, pageFilter, themeOf } from './readerSettings'
  import { readerSettings } from './settingsStore.svelte'
  import ComicSettings from './ComicSettings.svelte'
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

  const SAVE_DELAY_MS = 800
  const TAP_ZONE = 0.3
  /** Waits before asking again for a page that did not load. */
  const RETRY_MS = [300, 1200]

  let count = $state(0)
  let status = $state<'loading' | 'ready' | 'error'>('loading')
  let error = $state('')
  let page = $state(0)
  let direction = $state(1)
  let barsVisible = $state(true)
  let panel = $state<'settings' | 'ambience' | 'notes' | null>(null)
  let stageWidth = $state(0)
  let stageHeight = $state(0)
  let sliderValue = $state<number | null>(null)
  let broken = $state(new Set<number>())
  /** How many times a page was asked for again. */
  let attempts = $state<Record<number, number>>({})
  const retries = new Set<ReturnType<typeof setTimeout>>()
  let strip = $state<HTMLDivElement>()
  let pagesArea = $state<HTMLDivElement>()

  const title = $derived(book.metadata.title ?? book.path.split('/').pop() ?? '')
  const kind = $derived(isComic(book.format) ? ('comic' as const) : ('scan' as const))
  const s = $derived(pagedSettings(readerSettings.value, kind))
  const theme = $derived(themeOf(s.theme, readerSettings.value))
  const filter = $derived(pageFilter(s.color, s.brightness, s.contrast))
  const rtl = $derived(s.direction === 'rtl')
  const double = $derived(s.mode === 'pages' && s.spread === 'auto' && wantsDouble(stageWidth, stageHeight))
  const list = $derived(spreads(count, double))
  const spreadIndex = $derived(spreadOf(list, page))
  const visible = $derived(list[spreadIndex] ?? [])

  // ── Progress ─────────────────────────────────────────────────────────────
  let saveTimer: ReturnType<typeof setTimeout> | undefined
  let dirty = false

  function flush() {
    clearTimeout(saveTimer)
    if (!dirty || count === 0) return
    dirty = false
    const last = Math.max(0, count - 1)
    const p = untrack(() => page)
    // The last spread or the bottom of the strip is the end, even when the
    // page kept is not the last one (two pages shown, a short last page).
    const end = untrack(() => atEnd) || p >= last
    api.setProgress(book.id, pageLocator(p), end ? 1 : last ? p / last : 1, end).catch((e) => console.error('saving progress failed', e))
  }

  let lastPage = -1
  $effect(() => {
    void page
    if (status !== 'ready') return
    if (lastPage >= 0 && page !== lastPage) {
      ambience.pageTurned()
      readingLog.pageTurned()
    }
    lastPage = page
    dirty = true
    clearTimeout(saveTimer)
    saveTimer = setTimeout(flush, SAVE_DELAY_MS)
  })

  // Preload the pages around the current spread.
  $effect(() => {
    for (const offset of [1, 2, -1]) {
      const spread = list[spreadIndex + offset]
      for (const p of spread ?? []) new Image().src = comicPageUrl(book.id, p)
    }
  })

  // ── Navigation ───────────────────────────────────────────────────────────
  function goTo(p: number) {
    const target = Math.max(0, Math.min(count - 1, p))
    direction = target >= page ? 1 : -1
    page = target
    notes.chosen = notes.card = null
    if (s.mode === 'strip') goInStrip(target, 0)
  }

  function togglePanel(p: NonNullable<typeof panel>) {
    panel = panel === p ? null : p
    barsVisible = true
  }

  // ── Highlights, notes and bookmarks ──────────────────────────────────────
  // svelte-ignore state_referenced_locally
  const notes = new PageNotes(book, () => count)

  /** In the strip: how far down its page the screen is, and how much of the page it shows. */
  let place = $state({ y: 0, screen: 1 })
  const shown = $derived(s.mode === 'pages' ? visible : [page])
  const pageBookmark = $derived(
    shown
      .flatMap((p) => notes.byPage.get(p) ?? [])
      .find(({ annotation: a, rects }) => a.kind === 'bookmark' && (s.mode === 'pages' || Math.abs((rects[0]?.y ?? 0) - place.y) < place.screen * 0.9))?.annotation,
  )

  /** At the bottom of the strip the last page is the one read, however short it is. */
  function atBottom() {
    if (strip && count > 0 && strip.scrollTop > 0 && strip.scrollTop + strip.clientHeight >= strip.scrollHeight - 2) page = count - 1
  }

  function readPlace() {
    const el = strip?.querySelector<HTMLElement>(`[data-page="${page}"]`)
    if (!strip || !el?.offsetHeight) return
    const screen = strip.clientHeight / el.offsetHeight
    place = { screen, y: screen < 1 ? Math.min(1, Math.max(0, (strip.scrollTop - el.offsetTop) / el.offsetHeight)) : 0 }
  }

  $effect(() => {
    void page
    untrack(readPlace)
  })

  function toggleBookmark() {
    if (pageBookmark) notes.remove(pageBookmark)
    else notes.bookmark(page, s.mode === 'strip' ? place.y : 0)
  }

  function markArea() {
    panel = null
    notes.toggleMarking()
  }

  function goToAnnotation(a: Annotation) {
    const to = placeOf(a.locator)
    if (!to) return
    goTo(to.page)
    if (s.mode === 'strip') goInStrip(to.page, to.y)
  }

  /** Where each picture on screen is inside the spread, to mark over it. */
  let boxes = $state<Record<number, { left: number; top: number; width: number; height: number }>>({})

  function measurePages(node: HTMLElement, _changes: unknown) {
    const measure = () => {
      boxes = Object.fromEntries(
        [...node.querySelectorAll('img')].map((i) => [i.dataset.page, { left: i.offsetLeft, top: i.offsetTop, width: i.offsetWidth, height: i.offsetHeight }]),
      )
    }
    const observer = new ResizeObserver(measure)
    const observe = () => [node, ...node.querySelectorAll('img')].forEach((el) => observer.observe(el))
    observe()
    return { update: observe, destroy: () => observer.disconnect() }
  }

  // ── Next and previous chapter ────────────────────────────────────────────
  // svelte-ignore state_referenced_locally
  const chapters = new Chapters(book, onopen, () => flush())
  const atEnd = $derived(status === 'ready' && count > 0 && (s.mode === 'pages' ? spreadIndex === list.length - 1 : page >= count - 1))
  const atStart = $derived(status === 'ready' && (s.mode === 'pages' ? spreadIndex === 0 : page === 0))
  $effect(() => {
    if (!atEnd && !atStart) chapters.moved()
  })
  const pastEnd = () => chapters.pastEdge('next') && (barsVisible = true)
  const pastStart = () => chapters.pastEdge('prev') && (barsVisible = true)

  const next = () => (list[spreadIndex + 1] ? goTo(list[spreadIndex + 1][0]) : pastEnd())
  const prev = () => (list[spreadIndex - 1] ? goTo(list[spreadIndex - 1][0]) : pastStart())
  const goLeft = () => (rtl ? next() : prev())
  const goRight = () => (rtl ? prev() : next())

  // ── Reading guide, for scanned books ─────────────────────────────────────
  // A DjVu page is a picture, with no lines to find: the band is about one
  // line of the page, follows the pointer, and ↑ ↓ move it a line at a time.
  let stageEl = $state<HTMLDivElement>()
  let guide = $state<{ y: number; height: number; left: number; width: number } | null>(null)
  let guideX: number | null = null
  const guideOn = $derived(kind === 'scan' && readerSettings.value.guide)

  function guidePage(x: number, y: number): DOMRect | null {
    const el = document.elementsFromPoint(x, y).find((e) => e.matches('[data-page]')) as HTMLElement | undefined
    return el?.getBoundingClientRect() ?? null
  }

  /** A book page holds some 38 lines: that is the band's height, at any zoom. */
  const guideHeight = (page: DOMRect) => Math.round(Math.max(20, Math.min(72, page.height / 38 + 10)))

  function placeGuide(y: number, page: DOMRect) {
    if (!stageEl) return
    const st = stageEl.getBoundingClientRect()
    const height = guideHeight(page)
    const left = Math.max(page.left, st.left) - st.left
    const right = Math.min(page.right, st.right) - st.left
    guide = { y: y - st.top, height, left, width: right - left }
  }

  function onGuideMove(e: PointerEvent) {
    if (!guideOn) return
    guideX = e.clientX
    const page = guidePage(e.clientX, e.clientY)
    if (page) placeGuide(e.clientY, page)
  }

  function guideStep(dir: 1 | -1) {
    if (!stageEl) return
    const st = stageEl.getBoundingClientRect()
    const x = guideX ?? st.left + st.width / 2
    const from = guide ? guide.y + st.top : st.top + st.height / 3
    const page = guidePage(x, from) ?? guidePage(st.left + st.width / 2, st.top + st.height / 2)
    if (!page) return
    const step = guideHeight(page) - 8
    const y = from + dir * step
    const half = guideHeight(page) / 2
    if (y - half > Math.max(st.top, page.top) && y + half < Math.min(st.bottom, page.bottom)) return placeGuide(y, page)
    // Past the screen: the strip scrolls under the band.
    if (s.mode === 'strip' && strip) {
      strip.scrollBy({ top: dir * step })
      placeGuide(from, page)
    }
  }

  $effect(() => {
    if (!guideOn) guide = null
  })

  function onKey(e: KeyboardEvent) {
    if (handleGlobalKey(e)) return
    if (status !== 'ready' && e.key === 'Escape') return onclose()
    if (status !== 'ready') return
    if (typing(e)) return
    const pages = s.mode === 'pages'
    const letter = plain(e) ? e.key.toLowerCase() : ''
    if (letter === 'a' || letter === 'm' || letter === 'n') {
      e.preventDefault()
      togglePanel(letter === 'a' ? 'settings' : letter === 'm' ? 'ambience' : 'notes')
      return
    }
    if (letter === 'b' || letter === 's') {
      e.preventDefault()
      if (letter === 'b') toggleBookmark()
      else markArea()
      return
    }
    if (letter === 'h') {
      e.preventDefault()
      barsVisible = !barsVisible
      return
    }
    if (!plain(e) && e.key !== 'Escape') return
    if (guideOn && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault()
      guideStep(e.key === 'ArrowDown' ? 1 : -1)
      return
    }
    switch (e.key) {
      case 'ArrowLeft':
        if (!pages) return
        goLeft()
        break
      case 'ArrowRight':
        if (!pages) return
        goRight()
        break
      case 'PageDown':
      case ' ':
        if (!pages) {
          if (atEnd && chapters.following) pastEnd()
          else return
          break
        }
        next()
        break
      case 'PageUp':
        if (!pages) return
        prev()
        break
      case 'Home':
        goTo(0)
        break
      case 'End':
        goTo(count - 1)
        break
      case 'Escape':
        if (notes.dismiss()) break
        if (panel) panel = null
        else onclose()
        break
      default:
        return
    }
    e.preventDefault()
  }

  const gestures = readerGestures({
    settings: () => ui.value.gestures,
    turns: (axis, dir) => {
      if (s.mode !== 'pages' || !pagesArea) return false
      // A page larger than the window scrolls to its end first.
      if (axis === 'x') return pagesArea.scrollWidth <= pagesArea.clientWidth + 1
      const left = dir > 0 ? pagesArea.scrollHeight - pagesArea.clientHeight - pagesArea.scrollTop : pagesArea.scrollTop
      return left <= 1
    },
    turn: (dir) => (dir < 0 ? goLeft() : goRight()),
    step: (dir) => (s.mode === 'strip' ? (dir > 0 && page >= count - 1 ? pastEnd() : dir < 0 && page === 0 ? pastStart() : goTo(page + dir)) : dir < 0 ? prev() : next()),
    close: () => onclose(),
  })

  function onStageClick(e: MouseEvent) {
    if (panel === 'settings') {
      panel = null
      return
    }
    // A click on a highlight opens it; anywhere else, it closes what is open.
    const open = notes.dismiss()
    const at = pagePoint(e.currentTarget as HTMLElement, e.clientX, e.clientY)
    if ((at && notes.openAt(at.page, at, e.clientX, e.clientY)) || open) return
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
    const rel = (e.clientX - rect.left) / rect.width
    const edge = s.mode === 'pages' ? edgeWidth(ui.value.gestures.edges, TAP_ZONE) : 0
    if (rel < edge) goLeft()
    else if (rel > 1 - edge) goRight()
    else barsVisible = !barsVisible
  }

  // ── Strip mode ───────────────────────────────────────────────────────────
  /** Where to go once the picture loads and its page takes its real height. */
  let aim: { page: number; y: number } | null = null

  function goInStrip(p: number, y: number) {
    aim = y && shapes[p] === undefined ? { page: p, y } : null
    const el = strip?.querySelector<HTMLElement>(`[data-page="${p}"]`)
    if (strip && el) strip.scrollTop = el.offsetTop + Math.max(0, y * el.offsetHeight - strip.clientHeight / 4)
  }

  /** Tracks the page at the top of the strip as it scrolls (re-observes when the page count changes). */
  function trackPages(node: HTMLElement, _count: number) {
    const observer = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting) page = Number((e.target as HTMLElement).dataset.page)
        }
        atBottom()
      },
      { root: node, rootMargin: '0px 0px -70% 0px' },
    )
    // Only the pages near the screen are kept: a comic whole in memory takes
    // gigabytes. The others leave a gap of their size.
    const closer = new IntersectionObserver(
      (entries) => {
        const next = new Set(near)
        for (const e of entries) {
          const p = Number((e.target as HTMLElement).dataset.page)
          if (e.isIntersecting) next.add(p)
          else next.delete(p)
        }
        near = next
      },
      { root: node, rootMargin: '150% 0px' },
    )
    const observe = () =>
      node.querySelectorAll('[data-page]').forEach((el) => {
        observer.observe(el)
        closer.observe(el)
      })
    observe()
    return { destroy: () => (observer.disconnect(), closer.disconnect()), update: observe }
  }

  /** The shape of each page of the strip, known once it loads. */
  let shapes = $state<Record<number, number>>({})
  let near = $state(new Set<number>())
  const usualShape = $derived(Object.values(shapes)[0] ?? 2 / 3)

  function pageLoaded(p: number, img: HTMLImageElement) {
    if (!img.naturalHeight) return
    const shape = img.naturalWidth / img.naturalHeight
    const aimed = aim?.page === p ? aim : null
    if (aimed) tick().then(() => (goInStrip(aimed.page, aimed.y), (aim = null)))
    if (shapes[p] === shape) return
    const box = img.parentElement!
    const before = box.offsetHeight
    const above = strip && box.offsetTop + before <= strip.scrollTop
    shapes[p] = shape
    // Pages above that turn out taller or shorter must not move this one.
    if (above && !aimed) tick().then(() => strip && (strip.scrollTop += box.offsetHeight - before))
  }

  /** Where in its page the book was opened. */
  let startY = 0

  // Keep the place when switching to the strip.
  $effect(() => {
    if (s.mode === 'strip' && status === 'ready') queueMicrotask(() => goInStrip(untrack(() => page), startY))
  })

  function commitSlider() {
    if (sliderValue === null) return
    goTo(sliderValue)
    sliderValue = null
  }

  // One failed load says little about the file, so it is asked for again
  // before giving up on the page.
  function pageFailed(p: number) {
    const done = attempts[p] ?? 0
    if (done % (RETRY_MS.length + 1) === RETRY_MS.length) {
      broken = new Set(broken).add(p)
      return
    }
    const timer = setTimeout(() => {
      retries.delete(timer)
      attempts[p] = done + 1
    }, RETRY_MS[done % (RETRY_MS.length + 1)])
    retries.add(timer)
  }

  function tryAgain(e: MouseEvent, p: number) {
    e.stopPropagation()
    attempts[p] = (attempts[p] ?? 0) + 1
    broken = new Set([...broken].filter((b) => b !== p))
  }

  onMount(() => trackReading(book.id))

  onMount(() => {
    window.addEventListener('keydown', onKey)
    window.addEventListener('mouseup', gestures.mouseup)
    ambience.bookOpened()
    Promise.all([readerSettings.load(), api.comicPages(book.id)])
      .then(([, pages]) => {
        if (!pages.length) throw new Error(tr('This comic has no pages.'))
        count = pages.length
        const saved = placeOf(startAt) ?? placeOf(book.progress?.locator)
        page = Math.min(saved?.page ?? 0, count - 1)
        startY = saved?.y ?? 0
        notes.load()
        status = 'ready'
        void chapters.load()
      })
      .catch((e) => {
        status = 'error'
        error = errorMessage(e)
      })
  })

  onDestroy(() => {
    window.removeEventListener('keydown', onKey)
    window.removeEventListener('mouseup', gestures.mouseup)
    retries.forEach(clearTimeout)
    flush()
  })

</script>

{#snippet missing(p: number)}
  <div class="missing">
    <p>{tr('Page {p} could not be read.', { p: p + 1 })}</p>
    <button onclick={(e) => tryAgain(e, p)}>{tr('Try again')}</button>
  </div>
{/snippet}

<div
  class="reader"
  role="dialog"
  aria-modal="true"
  aria-label={tr('Reading {title}', { title })}
  in:rise={{ y: 0, scale: 0.985, duration: 320 }}
  style:--page-filter={filter}
  style:--page-layer={filter === 'none' ? 'auto' : 'filter'}
  style:--r-bg={theme.dark ? theme.bg : theme.chrome}
  style:--r-fg={theme.fg}
  style:--r-link={theme.link}
  style:--r-chrome={theme.chrome}
  style:--r-border={theme.chromeBorder}
  style:--r-muted={theme.muted}
  style:--r-hover={theme.dark ? 'rgb(255 255 255 / 0.06)' : 'rgb(0 0 0 / 0.05)'}
>
  <header class:hidden={!barsVisible}>
    <button class="icon" onclick={onclose} title={tr('Back to the library (Esc)')} aria-label={tr('Back to the library')}
      ><Icon name="chevronLeft" size={20} /></button
    >
    <div class="heading">
      <span class="title">{title}</span>
      {#if count}<span class="sub">{tr('Page {page} of {count}', { page: Math.min(page + 1, count), count })}</span>{/if}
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
      class:on={panel === 'settings'}
      onclick={() => togglePanel('settings')}
      title={tr('Comic settings (A)')}
      aria-label={tr('Comic settings')}><Icon name="settings" size={18} /></button
    >
  </header>

  <div class="stage" bind:this={stageEl} bind:clientWidth={stageWidth} bind:clientHeight={stageHeight} onpointermove={onGuideMove} role="presentation">
    {#if guideOn && guide && status === 'ready' && !panel}
      <div class="guide-wrap" aria-hidden="true">
        <div class="guide" style:top="{guide.y - guide.height / 2}px" style:height="{guide.height}px" style:left="{guide.left}px" style:width="{guide.width}px"></div>
      </div>
    {/if}
    {#if status === 'loading'}
      <p class="message">{tr('Opening comic…')}</p>
    {:else if status === 'error'}
      <div class="message">
        <p class="error">{tr('This comic could not be opened.')}</p>
        <p>{error}</p>
        <button onclick={onclose}>{tr('Back to the library')}</button>
      </div>
    {:else if s.mode === 'pages'}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="pages fit-{s.fit}" onwheel={gestures.wheel} bind:this={pagesArea} role="presentation" onclick={onStageClick}>
        {#key spreadIndex}
          <div
            class="spread"
            class:rtl
            class:two={visible.length === 2}
            use:measurePages={broken}
            in:fly={{ x: (rtl ? -direction : direction) * 60, duration: ms(220), opacity: 0 }}
          >
            {#each visible as p (p)}
              {#if broken.has(p)}
                {@render missing(p)}
              {:else}
                <img data-page={p} src={comicPageUrl(book.id, p, attempts[p])} alt={tr('Page {p}', { p: p + 1 })} draggable="false" onerror={() => pageFailed(p)} />
              {/if}
            {/each}
            {#each visible as p (p)}
              {@const box = boxes[p]}
              {#if box && (notes.byPage.has(p) || notes.pending(p).length)}
                <div class="over" style:left="{box.left}px" style:top="{box.top}px" style:width="{box.width}px" style:height="{box.height}px">
                  <PageMarks marks={notes.byPage.get(p) ?? []} pending={notes.pending(p)} />
                </div>
              {/if}
            {/each}
          </div>
        {/key}
      </div>
    {:else}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="strip width-{s.stripWidth}" class:gaps={s.gap === 'small'} bind:this={strip} use:trackPages={count} onscroll={() => (atBottom(), readPlace(), notes.moved())} role="presentation" onclick={onStageClick}>
        {#each Array.from({ length: count }, (_, i) => i) as p (p)}
          <div class="strip-page" data-page={p} style:aspect-ratio={broken.has(p) ? null : (shapes[p] ?? usualShape)}>
            {#if !near.has(p)}
              <!-- Far from the screen. -->
            {:else if broken.has(p)}
              {@render missing(p)}
            {:else}
              <img src={comicPageUrl(book.id, p, attempts[p])} alt={tr('Page {p}', { p: p + 1 })} decoding="async" draggable="false" onload={(e) => pageLoaded(p, e.currentTarget as HTMLImageElement)} onerror={() => pageFailed(p)} />
              {#if notes.byPage.has(p) || notes.pending(p).length}<PageMarks marks={notes.byPage.get(p) ?? []} pending={notes.pending(p)} />{/if}
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    <ChapterCard {chapters} {atEnd} />

    {#if notes.marking}<AreaPicker pages={strip ?? pagesArea} onpick={(c) => notes.picked(c)} />{/if}

    {#if panel === 'notes'}
      <aside class="settings" aria-label={tr('Notes')} in:rise={{ y: -6, duration: 180 }}>
        <NotesPanel
          annotations={notes.annotations}
          ongo={goToAnnotation}
          ondelete={(a) => notes.remove(a)}
          oncopyall={() => notes.copyAll()}
          hint={tr('Mark an area of the page with the button at the top, to highlight it or add a note.')}
        />
      </aside>
    {/if}

    {#if panel === 'ambience'}
      <aside class="settings ambience-panel" aria-label={tr('Ambience')} in:rise={{ y: -6, duration: 180 }}>
        <AmbiencePanel compact />
      </aside>
    {/if}

    {#if panel === 'settings'}
      <aside class="settings" aria-label={tr('Comic settings')} in:rise={{ y: -6, duration: 180 }}>
        <ComicSettings {kind} />
      </aside>
    {/if}
  </div>

  <footer class:hidden={!barsVisible}>
    <span class="meta">{count ? `${Math.min((sliderValue ?? page) + 1, count)} / ${count}` : ''}</span>
    <input
      type="range"
      min="0"
      max={Math.max(0, count - 1)}
      step="1"
      value={sliderValue ?? page}
      use:rangeFill={[sliderValue ?? page, count, rtl]}
      dir={rtl ? 'rtl' : 'ltr'}
      oninput={(e) => (sliderValue = Number(e.currentTarget.value))}
      onchange={commitSlider}
      disabled={status !== 'ready'}
      aria-label={tr('Page')}
    />
    <span class="meta right">{count ? `${Math.round((count > 1 ? page / (count - 1) : 1) * 100)}%` : ''}</span>
  </footer>

  <PageNotesLayer {notes} />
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
    margin-bottom: -41px;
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

  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .pages {
    position: absolute;
    inset: 0;
    display: flex;
    overflow: auto;
    user-select: none;
  }

  .spread {
    position: relative;
    display: flex;
    gap: 2px;
    margin: auto;
  }

  .over {
    position: absolute;
  }

  .spread.rtl {
    flex-direction: row-reverse;
  }

  .spread img {
    display: block;
    box-shadow: 0 6px 30px rgb(0 0 0 / 0.45);
  }

  /* Screen: the whole spread is visible, nothing scrolls. */
  .fit-screen .spread {
    width: 100%;
    height: 100%;
    align-items: center;
    justify-content: center;
    padding: 12px;
  }

  .fit-screen img {
    min-width: 0;
    min-height: 0;
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
  }

  .fit-screen .two img {
    max-width: calc(50% - 1px);
  }

  .fit-width .spread {
    width: 100%;
    margin-top: 0;
  }

  .fit-width img {
    width: 100%;
    height: auto;
  }

  .fit-width .two img {
    width: 50%;
  }

  .fit-height .spread {
    height: 100%;
  }

  .fit-height img {
    height: 100%;
    width: auto;
  }

  .strip {
    position: absolute;
    inset: 0;
    overflow-y: auto;
    overflow-anchor: none;
    display: flex;
    flex-direction: column;
    align-items: center;
  }

  .width-narrow {
    --strip-width: 620px;
  }

  .width-full {
    --strip-width: 100%;
  }

  .gaps {
    gap: 14px;
    padding: 14px 0;
  }

  .pages img,
  .strip img {
    filter: var(--page-filter);
    /* Its own layer, so that the filter is not worked out again on every scroll. */
    will-change: var(--page-layer);
  }

  .strip-page {
    position: relative;
    flex-shrink: 0;
    width: min(100%, var(--strip-width, 900px));
  }

  .strip-page img {
    display: block;
    width: 100%;
    height: auto;
  }

  .missing {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 12px;
    min-width: 240px;
    min-height: 320px;
    padding: 20px;
    border: 1px dashed var(--r-border);
    color: var(--r-muted);
    text-align: center;
  }

  .message {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    text-align: center;
    color: var(--r-muted);
  }

  .message .error {
    color: var(--danger);
  }

  .settings {
    --r-bg: var(--r-chrome);
    position: absolute;
    top: 10px;
    right: 12px;
    z-index: 3;
    width: 290px;
    max-height: calc(100% - 20px);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 14px;
    border-radius: 14px;
    background: var(--r-chrome);
    border: 1px solid var(--r-border);
    box-shadow: 0 14px 40px rgb(0 0 0 / 0.35);
  }

  .ambience-panel {
    width: 330px;
    max-height: calc(100% - 20px);
    overflow-y: auto;
  }

  .icon.playing {
    color: var(--r-link);
  }

  .meta {
    min-width: 80px;
    font-size: 12px;
    color: var(--r-muted);
    font-variant-numeric: tabular-nums;
  }

  .meta.right {
    text-align: right;
  }

  footer input[type='range'] {
    flex: 1;
  }

</style>
