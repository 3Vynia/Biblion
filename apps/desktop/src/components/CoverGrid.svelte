<script lang="ts">
  // Virtualised cover grid: only the rows in view (plus a few above and
  // below) exist in the DOM, whatever the size of the library. Data comes
  // from a PageCache that loads pages of 200 books on demand.
  import { tr } from '../lib/i18n.svelte'
  import type { PageCache } from '../lib/pageCache'
  import type { BookSummary } from '../lib/types'
  import { CAPTION, COVER_RATIO, GAP, gridMetrics, visibleRows } from '../lib/gridLayout'
  import { isAudio } from '../lib/format'
  import { AUDIO_RATIO } from '../lib/audioArt'
  import BookCover from './BookCover.svelte'
  import { asObject, COVER_WIDTH, ui } from '../lib/uiSettings.svelte'

  interface Props {
    cache: PageCache<BookSummary>
    /** Bumped by the parent whenever the cache changes. */
    version: number
    selectedId: number | null
    /** Only audiobooks: cells with the shape of a CD or a cassette. */
    audio?: boolean
    onselect: (book: BookSummary, index: number) => void
    onopen: (book: BookSummary) => void
    /** Selection mode: clicks tick books instead of opening them. */
    selecting?: boolean
    picked?: ReadonlySet<number>
    /** `range`: up to this book from the last one picked (Shift). */
    ontoggle?: (book: BookSummary, index: number, range: boolean) => void
    onmenu?: (e: MouseEvent, book: BookSummary, index: number) => void
    /** Dragging over the grid: the books under the box, then `null` when it ends. */
    onband?: (indexes: number[] | null, additive: boolean) => void
    /** The Delete key, while books are picked. */
    ondelete?: () => void
  }

  let { cache, version, selectedId, audio = false, onselect, onopen, selecting = false, picked, ontoggle, onmenu, onband, ondelete }: Props = $props()
  const anyPicked = $derived(selecting && (picked?.size ?? 0) > 0)

  const PADDING = 24

  let viewport: HTMLDivElement
  let width = $state(0)
  let height = $state(0)
  let scrollTop = $state(0)

  const total = $derived.by(() => (void version, cache.total ?? 0))
  const captions = $derived(ui.value.showCaptions)
  const ratio = $derived(AUDIO_RATIO[ui.value.audioLook])
  const metrics = $derived(gridMetrics(width - PADDING * 2, total, COVER_WIDTH[ui.value.coverSize] * (asObject(audio) ? ratio : 1), captions ? CAPTION : 0, asObject(audio) ? 1 / ratio : COVER_RATIO))
  const range = $derived(visibleRows(metrics, Math.max(0, scrollTop - PADDING), height))

  $effect(() => {
    void version
    const cols = metrics.columns
    if (cache.total === null) {
      // First page of a new query: load what fits on screen.
      const rowsOnScreen = Math.ceil(height / metrics.rowHeight) + 1
      cache.ensure(0, cols * rowsOnScreen)
    } else if (range.lastRow >= range.firstRow) {
      cache.ensure(range.firstRow * cols, (range.lastRow + 1) * cols)
    }
  })

  const cells = $derived.by(() => {
    void version
    const out: { index: number; row: number; col: number; book: BookSummary | undefined }[] = []
    for (let row = range.firstRow; row <= range.lastRow; row++) {
      for (let col = 0; col < metrics.columns; col++) {
        const index = row * metrics.columns + col
        if (index >= total) break
        out.push({ index, row, col, book: cache.get(index) })
      }
    }
    return out
  })

  // ── Keyboard: arrows move between books, Enter reads, Space selects ──
  let cursor = $state(0)
  // Roving focus: one card is reachable with Tab, the cursor's or else the
  // first one on screen.
  const tabStop = $derived(cells.find((c) => c.index === cursor && c.book)?.index ?? cells.find((c) => c.book)?.index ?? -1)

  /** Scrolls a book into view and focuses its card once it is loaded. */
  function moveTo(index: number) {
    const last = total - 1
    if (last < 0) return
    index = Math.max(0, Math.min(last, index))
    cursor = index
    const row = Math.floor(index / metrics.columns)
    const top = PADDING + row * metrics.rowHeight
    if (top < viewport.scrollTop) viewport.scrollTop = top - PADDING
    else if (top + metrics.rowHeight > viewport.scrollTop + height) viewport.scrollTop = top + metrics.rowHeight - height + PADDING
    scrollTop = viewport.scrollTop
    cache.ensure(index, index + 1)
    const started = performance.now()
    const focus = () => {
      if (cursor !== index) return
      const card = viewport.querySelector<HTMLButtonElement>(`[data-index="${index}"]`)
      if (card) {
        card.focus({ preventScroll: true })
        // The details panel, when open, follows the cursor.
        const book = cache.get(index)
        if (book && selectedId !== null && !selecting) onselect(book, index)
      } else if (performance.now() - started < 3000) requestAnimationFrame(focus)
    }
    requestAnimationFrame(focus)
  }

  function click(e: MouseEvent, book: BookSummary, index: number) {
    if (held) return
    if (ontoggle && (selecting || e.ctrlKey || e.metaKey || e.shiftKey)) ontoggle(book, index, e.shiftKey)
    else onselect(book, index)
  }

  // A long press with a finger picks the book, as the right button has no
  // equal on a touch screen.
  let held = false
  let press: ReturnType<typeof setTimeout> | undefined
  function down(e: PointerEvent, book: BookSummary, index: number) {
    held = false
    clearTimeout(press)
    if (e.pointerType !== 'touch' || !ontoggle) return
    press = setTimeout(() => {
      held = true
      ontoggle(book, index, false)
    }, 480)
  }
  const up = () => clearTimeout(press)

  function onKey(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return
    if (ontoggle && e.key === ' ') {
      // Space picks the book under the cursor; with Shift, up to it.
      const book = cache.get(cursor)
      if (book) ontoggle(book, cursor, e.shiftKey)
      e.preventDefault()
      return
    }
    if (ondelete && anyPicked && (e.key === 'Delete' || e.key === 'Backspace')) {
      ondelete()
      e.preventDefault()
      return
    }
    const cols = metrics.columns
    const page = Math.max(1, Math.floor(height / metrics.rowHeight)) * cols
    const moves: Record<string, number> = {
      ArrowRight: 1,
      ArrowLeft: -1,
      ArrowDown: cols,
      ArrowUp: -cols,
      PageDown: page,
      PageUp: -page,
    }
    if (e.key in moves) {
      const to = Math.max(0, Math.min(total - 1, cursor + moves[e.key]))
      moveTo(to)
      // Shift and the arrows stretch the selection as the cursor goes.
      const book = cache.get(to)
      if (e.shiftKey && ontoggle && book && to !== cursor) ontoggle(book, to, true)
    }
    else if (e.key === 'Home') moveTo(0)
    else if (e.key === 'End') moveTo(total - 1)
    else if (e.key === 'Enter' && !selecting) {
      const book = cache.get(cursor)
      if (book) onopen(book)
    } else return
    e.preventDefault()
  }

  // ── Dragging a box over the covers picks the books under it ──
  let band = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null)
  let banding = $state(false)
  let bandAdd = false
  let pointer = { x: 0, y: 0 }
  let rolling = 0

  function at(clientX: number, clientY: number) {
    const box = viewport.getBoundingClientRect()
    return { x: clientX - box.left, y: clientY - box.top + viewport.scrollTop }
  }

  function bandDown(e: PointerEvent) {
    if (!onband || e.button !== 0 || e.pointerType === 'touch') return
    if ((e.target as HTMLElement).closest('.card, button, a, input')) return
    const p = at(e.clientX, e.clientY)
    band = { x0: p.x, y0: p.y, x1: p.x, y1: p.y }
    banding = false
    bandAdd = e.ctrlKey || e.metaKey || e.shiftKey
    pointer = { x: e.clientX, y: e.clientY }
    viewport.setPointerCapture(e.pointerId)
    e.preventDefault()
  }

  function bandMove(e: PointerEvent) {
    if (!band) return
    pointer = { x: e.clientX, y: e.clientY }
    stretch()
    if (banding && !rolling) rolling = requestAnimationFrame(roll)
  }

  function stretch() {
    if (!band) return
    const p = at(pointer.x, pointer.y)
    band = { ...band, x1: p.x, y1: p.y }
    if (!banding && Math.hypot(band.x1 - band.x0, band.y1 - band.y0) < 6) return
    banding = true
    onband?.(underBand(band), bandAdd)
  }

  /** Near the top or bottom edge, the grid scrolls on while dragging. */
  function roll() {
    rolling = 0
    if (!band || !banding) return
    const box = viewport.getBoundingClientRect()
    const edge = 48
    const speed = pointer.y > box.bottom - edge ? pointer.y - (box.bottom - edge) : pointer.y < box.top + edge ? pointer.y - (box.top + edge) : 0
    if (speed !== 0) {
      viewport.scrollTop += speed * 0.5
      stretch()
      rolling = requestAnimationFrame(roll)
    }
  }

  function bandUp() {
    if (!band) return
    if (banding) onband?.(null, bandAdd)
    band = null
    banding = false
    cancelAnimationFrame(rolling)
    rolling = 0
  }

  function underBand(b: { x0: number; y0: number; x1: number; y1: number }) {
    const [left, right] = [Math.min(b.x0, b.x1), Math.max(b.x0, b.x1)]
    const [top, bottom] = [Math.min(b.y0, b.y1), Math.max(b.y0, b.y1)]
    const { columns, cardWidth, rowHeight } = metrics
    const out: number[] = []
    const firstRow = Math.max(0, Math.floor((top - PADDING) / rowHeight))
    const lastRow = Math.min(metrics.rows - 1, Math.floor((bottom - PADDING) / rowHeight))
    for (let row = firstRow; row <= lastRow; row++) {
      const y = PADDING + row * rowHeight
      if (y > bottom || y + rowHeight - GAP < top) continue
      for (let col = 0; col < columns; col++) {
        const x = PADDING + col * (cardWidth + GAP)
        if (x > right || x + cardWidth < left) continue
        const index = row * columns + col
        if (index < total) out.push(index)
      }
    }
    return out
  }

  export function scrollToTop() {
    if (viewport) viewport.scrollTop = 0
    scrollTop = 0
  }
</script>

<div
  class="viewport"
  bind:this={viewport}
  bind:clientWidth={width}
  bind:clientHeight={height}
  onscroll={() => (scrollTop = viewport.scrollTop)}
  role="grid"
  aria-rowcount={metrics.rows}
  aria-label={tr('Books')}
  tabindex="-1"
  onkeydown={onKey}
  onpointerdown={bandDown}
  onpointermove={bandMove}
  onpointerup={bandUp}
  onpointercancel={bandUp}
  onfocusin={(e) => {
    const i = (e.target as HTMLElement).dataset?.index
    if (i !== undefined) cursor = Number(i)
  }}
>
  <div class="spacer" style:height="{metrics.totalHeight + PADDING * 2}px">
    {#if band && banding}
      <div
        class="band"
        aria-hidden="true"
        style:left="{Math.min(band.x0, band.x1)}px"
        style:top="{Math.min(band.y0, band.y1)}px"
        style:width="{Math.abs(band.x1 - band.x0)}px"
        style:height="{Math.abs(band.y1 - band.y0)}px"
      ></div>
    {/if}
    {#each cells as cell (cell.index)}
      {@const x = PADDING + cell.col * (metrics.cardWidth + GAP)}
      {@const y = PADDING + cell.row * metrics.rowHeight}
      <div
        class="cell"
        style:width="{metrics.cardWidth}px"
        style:transform="translate({x}px, {y}px)"
        role="gridcell"
        aria-rowindex={cell.row + 1}
      >
        {#if cell.book}
          {@const book = cell.book}
          {@const isPicked = selecting && !!picked?.has(book.id)}
          <button
            class="card"
            class:selected={!selecting && book.id === selectedId}
            class:selecting
            class:picked={isPicked}
            class:dimmed={anyPicked && !isPicked}
            aria-pressed={selecting ? isPicked : undefined}
            onclick={(e) => click(e, book, cell.index)}
            oncontextmenu={(e) => onmenu?.(e, book, cell.index)}
            onpointerdown={(e) => down(e, book, cell.index)}
            onpointerup={up}
            onpointercancel={up}
            onpointermove={(e) => (Math.abs(e.movementX) > 3 || Math.abs(e.movementY) > 3) && up()}
            ondblclick={() => !selecting && onopen(book)}
            data-index={cell.index}
            tabindex={cell.index === tabStop ? 0 : -1}
            title={book.title}
          >
            {#if selecting}
              <span class="tick" aria-hidden="true">
                <svg viewBox="0 0 24 24" width="13" height="13"><path d="M5 12.5 10 17 19 7" /></svg>
              </span>
            {/if}
            <div class="cover" class:audio-holder={asObject(isAudio(book.format))} style:height="{metrics.coverHeight}px">
              <BookCover title={book.title} author={book.authors[0]} coverKey={book.cover_key} audio={asObject(isAudio(book.format))} progress={book.progress} />
              {#if !asObject(isAudio(book.format))}<span class="sheen" aria-hidden="true"></span>{/if}
              {#if isPicked}<span class="veil" aria-hidden="true"></span>{/if}
              {#if book.favorite}<span class="fav" aria-label={tr('Favourite')}>♥</span>{/if}
              {#if book.progress !== null && book.progress > 0}
                <div class="progress" style:width="{Math.round(book.progress * 100)}%"></div>
              {/if}
              {#if !asObject(isAudio(book.format))}<span class="badge">{isAudio(book.format) ? tr('AUDIOBOOK') : book.format.toUpperCase()}</span>{/if}
            </div>
            {#if captions}
              <div class="caption">
                <div class="title">{book.title}</div>
                <div class="author">{book.authors.join(', ') || tr('Unknown author')}</div>
              </div>
            {/if}
          </button>
        {:else}
          <div class="skeleton" style:height="{metrics.coverHeight}px"></div>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .viewport {
    position: relative;
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    contain: strict;
  }

  .spacer {
    position: relative;
    width: 100%;
  }

  .cell {
    position: absolute;
    top: 0;
    left: 0;
    will-change: transform;
  }

  .card {
    display: block;
    width: 100%;
    padding: 0;
    border: none;
    background: none;
    text-align: left;
    border-radius: var(--radius);
  }

  .card:hover:not(:disabled) {
    background: none;
  }

  .cover {
    position: relative;
    border-radius: 3px 6px 6px 3px;
    overflow: hidden;
    background: var(--surface-2);
    box-shadow: var(--shadow);
    transition:
      transform 260ms var(--ease),
      box-shadow 260ms var(--ease);
  }

  /* Spine highlight, like light on a real book. */
  .cover::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgb(0 0 0 / 0.18), rgb(255 255 255 / 0.12) 3%, transparent 7%);
    pointer-events: none;
  }

  .card:hover .cover {
    transform: translateY(-5px) rotate(-0.5deg);
    box-shadow: var(--shadow-lift);
  }

  /* Full effects: the book turns a little towards you and light runs over it. */
  :global(html[data-effects='full']) .card:not(.selecting):hover .cover:not(.audio-holder) {
    transform: perspective(700px) translateY(-7px) rotateY(-7deg) rotateX(2deg);
  }

  .sheen {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    display: none;
  }

  :global(html[data-effects='full']) .sheen {
    display: block;
  }

  .sheen::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    width: 45%;
    background: linear-gradient(90deg, transparent, rgb(255 255 255 / 0.2), transparent);
    transform: translateX(-130%) skewX(-18deg);
  }

  .card:not(.selecting):hover .sheen::after {
    animation: sheen 900ms var(--ease);
  }

  @keyframes sheen {
    to {
      transform: translateX(260%) skewX(-18deg);
    }
  }

  .card.selected .cover {
    outline: 3px solid var(--accent);
    outline-offset: 3px;
  }

  /* Selection: a round mark on the corner of each cover, half outside it,
     so it never covers the title printed on the cover. */
  .tick {
    position: absolute;
    top: -9px;
    left: -9px;
    z-index: 3;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 2px solid #fff;
    background: rgb(20 20 22 / 0.45);
    backdrop-filter: blur(6px);
    box-shadow:
      0 0 0 1px rgb(0 0 0 / 0.28),
      0 3px 10px rgb(0 0 0 / 0.35);
    opacity: 0;
    transform: scale(0.8);
    transition:
      opacity 160ms ease,
      transform 240ms var(--ease),
      background 160ms ease,
      border-color 160ms ease;
  }

  .tick svg {
    fill: none;
    stroke: var(--accent-text);
    stroke-width: 3;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-dasharray: 22;
    stroke-dashoffset: 22;
    transition: stroke-dashoffset 260ms var(--ease) 40ms;
  }

  .card.selecting .tick {
    opacity: 1;
    transform: none;
    animation: appear 240ms var(--ease) both;
  }

  @keyframes appear {
    from {
      opacity: 0;
      transform: scale(0.6);
    }
  }

  .card:not(.picked):hover .tick {
    background: color-mix(in srgb, var(--accent) 45%, rgb(20 20 22 / 0.5));
  }

  .card.picked .tick {
    border-color: var(--accent);
    background: var(--accent);
    animation: pop 320ms var(--ease);
  }

  .card.picked .tick svg {
    stroke-dashoffset: 0;
  }

  @keyframes pop {
    40% {
      transform: scale(1.22);
    }
  }

  .card.selecting .fav {
    opacity: 0;
  }

  .card.selecting .cover {
    transition:
      transform 240ms var(--ease),
      box-shadow 240ms var(--ease),
      filter 240ms ease;
  }

  .card.selecting:hover .cover {
    transform: translateY(-2px);
  }

  .card.picked .cover,
  .card.picked:hover .cover {
    transform: none;
    box-shadow:
      0 0 0 2.5px var(--accent),
      0 0 0 7px color-mix(in srgb, var(--accent) 22%, transparent),
      var(--shadow-lift);
  }

  .veil {
    position: absolute;
    inset: 0;
    z-index: 1;
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    pointer-events: none;
    animation: veil 240ms ease;
  }

  @keyframes veil {
    from {
      opacity: 0;
    }
  }

  /* While some are picked, the others step back. */
  .card.dimmed .cover {
    filter: saturate(0.55) brightness(0.72);
  }

  .card.dimmed:hover .cover {
    filter: saturate(0.85) brightness(0.9);
  }

  .card.dimmed .caption {
    opacity: 0.6;
  }

  .caption {
    transition: opacity 240ms ease;
  }

  .band {
    position: absolute;
    z-index: 5;
    border: 1.5px solid var(--accent);
    border-radius: 6px;
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    pointer-events: none;
  }

  .card {
    position: relative;
  }

  .fav {
    position: absolute;
    top: 6px;
    left: 8px;
    z-index: 1;
    color: #ff6b6b;
    font-size: 15px;
    text-shadow: 0 1px 3px rgb(0 0 0 / 0.6);
  }

  .progress {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 4px;
    background: var(--accent);
  }

  :global(html[data-effects='full']) .progress {
    background: linear-gradient(90deg, var(--accent), color-mix(in srgb, var(--accent) 60%, white));
    box-shadow: 0 0 8px color-mix(in srgb, var(--accent) 70%, transparent);
  }

  /* On an audiobook, the marks go with the drawing and not with the cell. */
  .card:is(.selected, .picked) .audio-holder {
    outline: none;
  }

  .card.selected .audio-holder :global(.audio-art) {
    outline: 3px solid var(--accent);
    outline-offset: 3px;
  }

  .card.picked .audio-holder,
  .card.picked:hover .audio-holder {
    box-shadow: none;
  }

  .card.picked .audio-holder :global(.audio-art) {
    box-shadow:
      0 0 0 2.5px var(--accent),
      0 0 0 7px color-mix(in srgb, var(--accent) 22%, transparent);
  }

  .audio-holder .progress {
    bottom: -6px;
    height: 3px;
    border-radius: 2px;
  }

  .audio-holder .fav {
    top: auto;
    bottom: 4%;
    left: 5%;
  }

  .badge {
    position: absolute;
    top: 6px;
    right: 6px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.04em;
    padding: 2px 5px;
    border-radius: 3px;
    background: rgb(0 0 0 / 0.55);
    color: #fff;
  }

  .caption {
    padding: 8px 2px 0;
    height: 52px;
  }

  .title,
  .author {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .title {
    font-weight: 600;
  }

  .author {
    color: var(--muted);
    font-size: 12px;
    margin-top: 2px;
  }

  .skeleton {
    border-radius: 4px;
    background: var(--surface-2);
    animation: pulse 1.2s ease-in-out infinite;
  }

  @keyframes pulse {
    50% {
      opacity: 0.55;
    }
  }
</style>
