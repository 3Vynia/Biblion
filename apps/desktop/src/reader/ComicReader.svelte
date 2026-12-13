<script lang="ts">
  // Comic reader (CBZ, CBR, CB7, CBT), and of scanned books (DjVu). Pages load as images from the `comic://` scheme; the
  // position is saved as "page:N".
  import { msg, tr } from '../lib/i18n.svelte'
  import { onDestroy, onMount, tick, untrack } from 'svelte'
  import { fly } from 'svelte/transition'
  import Icon from '../components/Icon.svelte'
  import { api, comicPageUrl, errorMessage } from '../lib/api'
  import { isComic } from '../lib/format'
  import { ms, rise } from '../lib/motion'
  import type { Book } from '../lib/types'
  import { pageFromLocator, pageLocator, spreadOf, spreads, wantsDouble } from './comicLayout'
  import { THEMES, type ComicDirection, type ComicFit, type ComicMode, type ComicSpread, type ThemeId } from './readerSettings'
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
  }

  let { book, startAt, onclose }: Props = $props()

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
  let showSettings = $state(false)
  let showAmbience = $state(false)
  let stageWidth = $state(0)
  let stageHeight = $state(0)
  let sliderValue = $state<number | null>(null)
  let broken = $state(new Set<number>())
  /** How many times a page was asked for again. */
  let attempts = $state<Record<number, number>>({})
  const retries = new Set<ReturnType<typeof setTimeout>>()
  let strip = $state<HTMLDivElement>()

  const title = $derived(book.metadata.title ?? book.path.split('/').pop() ?? '')
  const s = $derived(readerSettings.value)
  const theme = $derived(THEMES[s.theme])
  const rtl = $derived(s.comicDirection === 'rtl' && isComic(book.format))
  const double = $derived(s.comicMode === 'pages' && s.comicSpread === 'auto' && wantsDouble(stageWidth, stageHeight))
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
    api.setProgress(book.id, pageLocator(p), last ? p / last : 1, p >= last).catch((e) => console.error('saving progress failed', e))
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
    if (s.comicMode === 'strip') scrollStripTo(target)
  }

  const next = () => (list[spreadIndex + 1] ? goTo(list[spreadIndex + 1][0]) : undefined)
  const prev = () => (list[spreadIndex - 1] ? goTo(list[spreadIndex - 1][0]) : undefined)
  const goLeft = () => (rtl ? next() : prev())
  const goRight = () => (rtl ? prev() : next())

  function onKey(e: KeyboardEvent) {
    if (handleGlobalKey(e)) return
    if (status !== 'ready') return
    if (typing(e)) return
    const pages = s.comicMode === 'pages'
    const letter = plain(e) ? e.key.toLowerCase() : ''
    if (letter === 'a' || letter === 'm') {
      e.preventDefault()
      barsVisible = true
      if (letter === 'a') [showSettings, showAmbience] = [!showSettings, false]
      else [showAmbience, showSettings] = [!showAmbience, false]
      return
    }
    if (letter === 'h') {
      e.preventDefault()
      barsVisible = !barsVisible
      return
    }
    if (!plain(e) && e.key !== 'Escape') return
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
        if (!pages) return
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
        if (showSettings || showAmbience) showSettings = showAmbience = false
        else onclose()
        break
      default:
        return
    }
    e.preventDefault()
  }

  function onStageClick(e: MouseEvent) {
    if (showSettings) {
      showSettings = false
      return
    }
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
    const rel = (e.clientX - rect.left) / rect.width
    if (s.comicMode === 'pages' && rel < TAP_ZONE) goLeft()
    else if (s.comicMode === 'pages' && rel > 1 - TAP_ZONE) goRight()
    else barsVisible = !barsVisible
  }

  // ── Strip mode ───────────────────────────────────────────────────────────
  function scrollStripTo(p: number) {
    strip?.querySelector<HTMLElement>(`[data-page="${p}"]`)?.scrollIntoView({ block: 'start' })
  }

  /** Tracks the page at the top of the strip as it scrolls (re-observes when the page count changes). */
  function trackPages(node: HTMLElement, _count: number) {
    const observer = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting) page = Number((e.target as HTMLElement).dataset.page)
        }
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
    if (shapes[p] === shape) return
    const box = img.parentElement!
    const before = box.offsetHeight
    const above = strip && box.offsetTop + before <= strip.scrollTop
    shapes[p] = shape
    // Pages above that turn out taller or shorter must not move this one.
    if (above) tick().then(() => strip && (strip.scrollTop += box.offsetHeight - before))
  }

  // Keep the place when switching to the strip.
  $effect(() => {
    if (s.comicMode === 'strip' && status === 'ready') queueMicrotask(() => scrollStripTo(untrack(() => page)))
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
    ambience.bookOpened()
    Promise.all([readerSettings.load(), api.comicPages(book.id)])
      .then(([, pages]) => {
        if (!pages.length) throw new Error(tr('This comic has no pages.'))
        count = pages.length
        const saved = pageFromLocator(startAt) ?? pageFromLocator(book.progress?.locator)
        page = Math.min(saved ?? 0, count - 1)
        status = 'ready'
      })
      .catch((e) => {
        status = 'error'
        error = errorMessage(e)
      })
  })

  onDestroy(() => {
    window.removeEventListener('keydown', onKey)
    retries.forEach(clearTimeout)
    flush()
  })

  const set = readerSettings.update.bind(readerSettings)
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
  style:--r-bg={theme.dark ? theme.bg : '#1b1b1d'}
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
      class="icon"
      class:on={showAmbience}
      class:playing={ambience.playing}
      onclick={() => ((showAmbience = !showAmbience), (showSettings = false))}
      title={tr('Ambience (M)')}
      aria-label={tr('Ambience')}><Icon name="sound" size={18} /></button
    >
    <button
      class="icon"
      class:on={showSettings}
      onclick={() => ((showSettings = !showSettings), (showAmbience = false))}
      title={tr('Comic settings (A)')}
      aria-label={tr('Comic settings')}><Icon name="settings" size={18} /></button
    >
  </header>

  <div class="stage" bind:clientWidth={stageWidth} bind:clientHeight={stageHeight}>
    {#if status === 'loading'}
      <p class="message">{tr('Opening comic…')}</p>
    {:else if status === 'error'}
      <div class="message">
        <p class="error">{tr('This comic could not be opened.')}</p>
        <p>{error}</p>
        <button onclick={onclose}>{tr('Back to the library')}</button>
      </div>
    {:else if s.comicMode === 'pages'}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="pages fit-{s.comicFit}" role="presentation" onclick={onStageClick}>
        {#key spreadIndex}
          <div
            class="spread"
            class:rtl
            class:two={visible.length === 2}
            in:fly={{ x: (rtl ? -direction : direction) * 60, duration: ms(220), opacity: 0 }}
          >
            {#each visible as p (p)}
              {#if broken.has(p)}
                {@render missing(p)}
              {:else}
                <img src={comicPageUrl(book.id, p, attempts[p])} alt={tr('Page {p}', { p: p + 1 })} draggable="false" onerror={() => pageFailed(p)} />
              {/if}
            {/each}
          </div>
        {/key}
      </div>
    {:else}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="strip" bind:this={strip} use:trackPages={count} role="presentation" onclick={onStageClick}>
        {#each Array.from({ length: count }, (_, i) => i) as p (p)}
          <div class="strip-page" data-page={p} style:aspect-ratio={broken.has(p) ? null : (shapes[p] ?? usualShape)}>
            {#if !near.has(p)}
              <!-- Far from the screen. -->
            {:else if broken.has(p)}
              {@render missing(p)}
            {:else}
              <img src={comicPageUrl(book.id, p, attempts[p])} alt={tr('Page {p}', { p: p + 1 })} decoding="async" draggable="false" onload={(e) => pageLoaded(p, e.currentTarget as HTMLImageElement)} onerror={() => pageFailed(p)} />
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    {#if showAmbience}
      <aside class="settings ambience-panel" aria-label={tr('Ambience')} in:rise={{ y: -6, duration: 180 }}>
        <AmbiencePanel compact />
      </aside>
    {/if}

    {#if showSettings}
      <aside class="settings" aria-label={tr('Comic settings')} in:rise={{ y: -6, duration: 180 }}>
        <ComicSettings />
        <span class="label">{tr('Theme')}</span>
        <div class="themes">
          {#each Object.entries(THEMES) as [id, t] (id)}
            <button
              class="theme"
              class:on={s.theme === id}
              style:background={t.bg}
              style:color={t.fg}
              title={tr(t.label)}
              aria-label={tr('{theme} theme', { theme: tr(t.label) })}
              onclick={() => set({ theme: id as ThemeId })}>Aa</button
            >
          {/each}
        </div>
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
    display: flex;
    gap: 2px;
    margin: auto;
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

  .strip-page {
    flex-shrink: 0;
    width: min(100%, 900px);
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
    /* The stage is always dark; this panel follows the theme. */
    --r-bg: var(--r-chrome);
    position: absolute;
    top: 10px;
    right: 12px;
    z-index: 3;
    width: 270px;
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

  .label {
    margin-top: 8px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--r-muted);
  }

  .themes {
    display: flex;
    gap: 6px;
  }

  /* Each theme is a small page in its own colours. */
  .theme {
    flex: 1;
    padding: 9px 0;
    border-radius: 4px 8px 8px 4px;
    border-color: var(--r-border);
    box-shadow: inset 5px 0 6px -5px rgb(0 0 0 / 0.35);
    font-family: var(--serif);
    font-size: 16px;
  }

  .theme.on {
    border-color: var(--r-link);
    outline: 2px solid var(--r-link);
    outline-offset: 1px;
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

  input[type='range'] {
    flex: 1;
  }
</style>
