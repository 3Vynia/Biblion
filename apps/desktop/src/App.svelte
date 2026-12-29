<script lang="ts">
  import { layout } from './lib/layout.svelte'
  import { tr, trn } from './lib/i18n.svelte'
  import { onMount, tick, untrack } from 'svelte'
  import Sidebar from './components/Sidebar.svelte'
  import BookDetail from './components/BookDetail.svelte'
  import ScanPanel from './components/ScanPanel.svelte'
  import Icon from './components/Icon.svelte'
  // The readers (and pdf.js) load when a book opens, not at startup.
  // One entry each: written as a chain of conditions, the bundler joins them
  // and some lose their styles.
  const READERS = {
    audio: () => import('./reader/AudioPlayer.svelte'),
    paged: () => import('./reader/ComicReader.svelte'),
    pdf: () => import('./reader/PdfReader.svelte'),
    text: () => import('./reader/EpubReader.svelte'),
  }
  const loadReader = (format: Format) => READERS[isAudio(format) ? 'audio' : isPaged(format) ? 'paged' : format === 'pdf' ? 'pdf' : 'text']()
  import HomeView from './views/HomeView.svelte'
  import BooksView from './views/BooksView.svelte'
  import AuthorsView from './views/AuthorsView.svelte'
  import SeriesView from './views/SeriesView.svelte'
  import CollectionsView from './views/CollectionsView.svelte'
  import FormatsView from './views/FormatsView.svelte'
  import StatsView from './views/StatsView.svelte'
  import HealthView from './views/HealthView.svelte'
  import SettingsView from './views/SettingsView.svelte'
  import SubjectsView from './views/SubjectsView.svelte'
  import NotesView from './views/NotesView.svelte'
  import DownloadsView from './views/DownloadsView.svelte'
  import FreeBooksView from './views/FreeBooksView.svelte'
  import CatalogsView from './views/CatalogsView.svelte'
  import MangaView from './views/MangaView.svelte'
  import { downloads } from './lib/downloads.svelte'
  import EmbedStatus from './components/EmbedStatus.svelte'
  import MiniPlayer from './components/MiniPlayer.svelte'
  import BulkEdit from './components/BulkEdit.svelte'
  import ContextMenu from './components/ContextMenu.svelte'
  import EditDetails from './components/EditDetails.svelte'
  import FileJob from './components/FileJob.svelte'
  import SwipeNav from './components/SwipeNav.svelte'
  import { bookActions } from './lib/bookActions.svelte'
  import { notices } from './lib/notice.svelte'
  import ConfirmDialog from './components/ConfirmDialog.svelte'
  import FolderAsk from './components/FolderAsk.svelte'
  import Welcome from './components/Welcome.svelte'
  import { folders } from './lib/folders.svelte'
  import ShortcutsHelp from './components/ShortcutsHelp.svelte'
  import WhatsNew from './components/WhatsNew.svelte'
  import { whatsNew } from './lib/whatsNew.svelte'
  import { handleGlobalKey, plain, typing } from './lib/shortcuts.svelte'
  import { api, errorMessage } from './lib/api'
  import { lookAtStart } from './lib/updates.svelte'
  import { READABLE, formatCount, isAudio, isPaged } from './lib/format'
  import { library } from './lib/library.svelte'
  import { rise } from './lib/motion'
  import { allBooks, audiobooks, favorites, nav, readingNow, routeKey, type Route } from './lib/nav.svelte'
  import { scan } from './lib/scan.svelte'
  import type { Book, BookSummary, Format } from './lib/types'
  import { ui } from './lib/uiSettings.svelte'
  import { dialog } from './lib/dialog.svelte'
  import { pdfCovers } from './lib/pdfCovers.svelte'

  const SEARCH_DEBOUNCE_MS = 180
  const REFRESH_DURING_SCAN_MS = 2500

  let roots = $state<string[]>([])
  let searchInput = $state('')
  /** Called up with Ctrl+K while the bar is hidden. */
  let searchOpen = $state(false)
  let searchField = $state<HTMLInputElement>()
  const searchShown = $derived(ui.value.searchAlways || searchOpen || !!searchInput)

  // A download folder can join the library: show the folders again.
  let rootsSeen = folders.rootsChanged
  $effect(() => {
    if (folders.rootsChanged === rootsSeen) return
    rootsSeen = folders.rootsChanged
    api.getRoots().then((r) => (roots = r)).catch(() => {})
  })

  let searchCalls = layout.searchCalls
  $effect(() => {
    if (layout.searchCalls !== searchCalls) {
      searchCalls = layout.searchCalls
      untrack(openSearch)
    }
  })

  async function openSearch() {
    searchOpen = true
    await tick()
    searchField?.focus()
    searchField?.select()
  }
  let search = $state('')
  let selectedId = $state<number | null>(null)
  let reading = $state<Book | null>(null)
  /** Where to open the reader instead of the saved position (e.g. a quote). */
  let readingAt = $state<string | undefined>(undefined)
  let showScan = $state(false)
  let startupError = $state<string | null>(null)

  // Debounce the global search box.
  $effect(() => {
    const value = searchInput
    const t = setTimeout(() => (search = value.trim()), SEARCH_DEBOUNCE_MS)
    return () => clearTimeout(t)
  })

  // Going anywhere (sidebar, Ctrl+1…8, a link, Back) ends the search, so
  // what is shown always matches what is selected.
  let lastMove = nav.moves
  $effect(() => {
    const moves = nav.moves
    if (moves === lastMove) return
    lastMove = moves
    untrack(() => {
      searchInput = ''
      search = ''
      searchOpen = false
    })
  })
  $effect(() => {
    nav.searching = !!search
  })

  // Show new books while a scan runs, without hammering the database.
  let lastRefresh = 0
  scan.onProgress = () => {
    const now = Date.now()
    if (now - lastRefresh < REFRESH_DURING_SCAN_MS) return
    lastRefresh = now
    library.changed()
  }
  scan.onFinished = () => {
    library.changed()
    pdfCovers.run()
  }

  // Don't render PDF covers while a book is open.
  $effect(() => {
    pdfCovers.paused = !!reading
  })

  // The backend rescans watched folders on its own; show what it found.
  // While a download keeps adding books, they are counted up and announced
  // at most once a minute.
  const NOTICE_GAP_MS = 60_000
  let pendingAdded = 0
  let lastNotice = 0
  let flushTimer: ReturnType<typeof setTimeout> | undefined
  const say = (text: string) => notices.say(text)
  downloads.start()
  downloads.onDone((d) => {
    if (d.kind === 'gutenberg' || d.kind === 'librivox') {
      library.changed()
      say(tr('“{title}” is in your library', { title: d.title }))
    } else say(tr('“{title}” is ready', { title: d.title }))
  })
  function announce() {
    flushTimer = undefined
    if (pendingAdded === 0) return
    say(trn(pendingAdded, '{n} new book in your library', '{n} new books in your library'))
    pendingAdded = 0
    lastNotice = Date.now()
  }
  onMount(() => {
    const unlisten = api.onLibraryChanged((report) => {
      library.changed()
      if (report.added === 0) return
      pdfCovers.run()
      pendingAdded += report.added
      const wait = lastNotice + NOTICE_GAP_MS - Date.now()
      if (wait <= 0) announce()
      else flushTimer ??= setTimeout(announce, wait)
    })
    return () => {
      unlisten.then((f) => f())
      clearTimeout(flushTimer)
    }
  })

  onMount(async () => {
    try {
      await ui.load()
      whatsNew.afterStart(ui.fresh)
      lookAtStart()
      roots = await api.getRoots()
      await library.refresh()
      const folders = roots.length + (await api.getAudioRoots()).length
      if (folders === 0) showScan = true
      else if (ui.value.scanOnStartup && !(await api.isScanning())) scan.start() // cheap incremental rescan
      else setTimeout(() => pdfCovers.run(), 3000)
    } catch (e) {
      startupError = errorMessage(e)
    }
  })

  async function openBook(summary: BookSummary) {
    if (!READABLE.has(summary.format)) {
      selectedId = summary.id
      return
    }
    try {
      readingAt = undefined
      reading = await api.getBook(summary.id)
    } catch {
      selectedId = summary.id // the detail panel shows the error
    }
  }

  async function openBookId(id: number) {
    try {
      const book = await api.getBook(id)
      readingAt = undefined
      reading = book
    } catch (e) {
      say(errorMessage(e))
    }
  }

  /** Opens a book at a given place, e.g. a highlight from the Notes screen. */
  async function openBookAt(bookId: number, locator: string) {
    try {
      const book = await api.getBook(bookId)
      readingAt = locator
      reading = book
    } catch {
      selectedId = bookId
    }
  }

  function closeReader() {
    reading = null
    library.changed() // progress changed
  }

  // Ctrl+1…9 jump to the main sections.
  const SECTION_KEYS: Record<string, () => Route> = {
    '1': () => ({ name: 'home' }),
    '2': allBooks,
    '3': readingNow,
    '4': favorites,
    '5': () => ({ name: 'notes' }),
    '6': () => ({ name: 'stats' }),
    '7': () => ({ name: 'authors' }),
    '8': () => ({ name: 'collections' }),
    '9': audiobooks,
    ',': () => ({ name: 'settings' }),
  }

  function onGlobalKey(e: KeyboardEvent) {
    if (dialog.current || bookActions.job) return
    // The readers handle keys themselves (their text can live in a frame).
    if (reading) return
    if (handleGlobalKey(e)) return
    if (showScan) return
    const inField = typing(e)
    const ctrl = e.ctrlKey || e.metaKey
    if (ctrl && !e.shiftKey && !e.altKey && SECTION_KEYS[e.key]) {
      e.preventDefault()
      selectedId = null
      nav.jump(SECTION_KEYS[e.key]())
    } else if ((e.key === '/' && plain(e) && !inField) || (ctrl && !e.shiftKey && e.key === 'f')) {
      // The screen's own search first; the whole library when it has none.
      e.preventDefault()
      // Pressed again from there, it goes on to the whole library.
      const own = document.querySelector<HTMLInputElement>('main [data-view-search]')
      if (own && !search && document.activeElement !== own) own.focus()
      else openSearch()
    } else if (ctrl && (e.key === 'k' || (e.shiftKey && e.key.toLowerCase() === 'f'))) {
      e.preventDefault()
      openSearch()
    } else if (ctrl && e.key === 'b') {
      e.preventDefault()
      layout.toggleSidebar()
    } else if (e.key === 'Escape') {
      if (searchInput || searchOpen) {
        searchInput = ''
        searchOpen = false
      }
      else if (selectedId !== null) selectedId = null
      else if (!inField && nav.canGoBack) nav.back()
    } else if (e.altKey && e.key === 'ArrowLeft' && nav.canGoBack) {
      nav.back()
    }
  }

  // The book panel takes a column when there is room; otherwise it floats
  // over the content so the grid keeps a usable width.
  const DETAIL_WIDTH = 360
  const MIN_CONTENT = 620
  let windowWidth = $state(typeof window === 'undefined' ? 1400 : window.innerWidth)
  const sidebarWidth = $derived(layout.sidebarCollapsed ? 68 : 232)
  const detailFloats = $derived(windowWidth - sidebarWidth - DETAIL_WIDTH < MIN_CONTENT)

  const route = $derived(nav.route)
  /** The book panel belongs to screens where books are picked. */
  // In narrow windows the details open over the grid, so the second click of a
  // double click lands on the backdrop: it still means "open this book".
  let lastClick = { x: 0, y: 0, at: -Infinity }
  const remember = (e: MouseEvent) => (lastClick = { x: e.clientX, y: e.clientY, at: e.timeStamp })
  function onScrim(e: MouseEvent) {
    const again = e.timeStamp - lastClick.at < 500 && Math.hypot(e.clientX - lastClick.x, e.clientY - lastClick.y) < 6
    if (again && selectedId !== null) openBookId(selectedId)
    else selectedId = null
  }

  // A book that went to the trash is not shown any more.
  $effect(() => {
    if (selectedId !== null && bookActions.gone.has(selectedId)) selectedId = null
  })

  /** Only text has the system's own menu (copy, paste…); books have theirs. */
  function onMenu(e: MouseEvent) {
    const t = e.target as HTMLElement
    if (!t.closest?.('input, textarea, [contenteditable="true"]') && !getSelection()?.toString()) e.preventDefault()
  }

  const showDetail = $derived(selectedId !== null && (!!search || route.name === 'home' || route.name === 'books'))
  const viewKey = $derived(search ? `search:${search}` : routeKey(route))
</script>

<svelte:window onkeydown={onGlobalKey} oncontextmenu={onMenu} bind:innerWidth={windowWidth} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="app" class:with-detail={showDetail && !detailFloats} onclickcapture={remember}>
  <Sidebar onopen={openBook} />

  <div class="main">
    <header class="topbar" class:tucked={!searchShown} inert={!searchShown}>
      <div class="search" class:active={!!searchInput}>
        <Icon name="search" size={17} />
        <input
          id="search"
          type="search"
          placeholder={tr('Search titles, authors, series, tags…')}
          autocomplete="off"
          spellcheck="false"
          bind:value={searchInput}
          bind:this={searchField}
          onblur={() => {
            if (!searchInput) searchOpen = false
          }}
        />
        {#if searchInput}
          <button class="ghost clear" onclick={() => (searchInput = '')} aria-label={tr('Clear search')}
            ><Icon name="close" size={14} /></button
          >
        {:else}
          <kbd>Ctrl K</kbd>
        {/if}
      </div>
    </header>

    <main>
      {#if startupError}
        <div class="fatal"><p class="error">{tr('Biblion could not start: {error}', { error: startupError })}</p></div>
      {:else}
        {#key viewKey}
          <div class="view" in:rise={{ y: 8, duration: 280 }}>
            {#if search}
              <BooksView
                title={tr('Search')}
                filter={{}}
                text={search}
                onsearch={(t) => (searchInput = t)}
                {selectedId}
                onselect={(b) => (selectedId = b.id)}
                onopen={openBook}
              />
            {:else if route.name === 'home'}
              <HomeView onselect={(b) => (selectedId = b.id)} onopen={openBook} onfolders={() => (showScan = true)} />
            {:else if route.name === 'books'}
              <BooksView
                title={route.subtitle ? route.title : tr(route.title)}
                subtitle={route.subtitle && tr(route.subtitle)}
                filter={route.filter}
                sort={route.sort}
                {selectedId}
                onselect={(b) => (selectedId = b.id)}
                onopen={openBook}
              />
            {:else if route.name === 'authors'}
              <AuthorsView />
            {:else if route.name === 'series'}
              <SeriesView />
            {:else if route.name === 'subjects'}
              <SubjectsView />
            {:else if route.name === 'notes'}
              <NotesView onopen={openBookAt} />
            {:else if route.name === 'stats'}
              <StatsView onopen={(b) => (selectedId = b.id)} />
            {:else if route.name === 'collections'}
              <CollectionsView />
            {:else if route.name === 'formats'}
              <FormatsView />
            {:else if route.name === 'health'}
              <HealthView />
            {:else if route.name === 'free'}
              <FreeBooksView source="gutenberg" onopen={openBookId} />
            {:else if route.name === 'free-audio'}
              <FreeBooksView source="librivox" onopen={openBookId} />
            {:else if route.name === 'catalogs'}
              <CatalogsView onopen={openBookId} />
            {:else if route.name === 'manga'}
              <MangaView onopen={openBookId} />
            {:else if route.name === 'downloads'}
              <DownloadsView onopen={openBookId} />
            {:else if route.name === 'settings'}
              <SettingsView {roots} onrootschange={(r) => (roots = r)} />
            {/if}
          </div>
        {/key}
      {/if}
    </main>
    <MiniPlayer onopen={(b) => ((readingAt = undefined), (reading = b))} />
  </div>

  {#if showDetail && selectedId !== null && !detailFloats}
    <BookDetail id={selectedId} onread={(b) => ((readingAt = undefined), (reading = b))} onclose={() => (selectedId = null)} />
  {/if}
</div>

{#if showDetail && selectedId !== null && detailFloats}
  <div class="scrim" role="presentation" onclick={onScrim}></div>
  <div class="drawer">
    <BookDetail id={selectedId} onread={(b) => ((readingAt = undefined), (reading = b))} onclose={() => (selectedId = null)} />
  </div>
{/if}

{#if showScan}
  <ScanPanel {roots} onrootschange={(r) => (roots = r)} onclose={() => (showScan = false)} />
{/if}

{#if reading}
  {#await loadReader(reading.format) then { default: Reader }}
    {#key reading.id}<Reader book={reading} startAt={readingAt} onclose={closeReader} onopen={openBookId} />{/key}
  {/await}
{/if}

<ConfirmDialog />
<FolderAsk />
<Welcome />
<ShortcutsHelp />
<WhatsNew />

<EmbedStatus />

<ContextMenu />
<SwipeNav
  off={!!reading || !!bookActions.job || showScan}
  canBack={!!search || nav.hasPast}
  canForward={!search && nav.hasFuture}
  onback={() => (search ? (searchInput = '') : nav.back())}
  onforward={() => nav.forward()}
/>

{#if bookActions.job}
  {@const job = bookActions.job}
  {#if job.kind === 'edit'}
    <BulkEdit ids={job.ids} onclose={() => bookActions.close()} />
  {:else if job.kind === 'files'}
    <FileJob task={job.task} ids={job.ids} onclose={() => bookActions.close()} />
  {:else}
    <EditDetails book={job.book} onclose={() => bookActions.close()} ondone={(text) => (bookActions.close(), notices.say(text))} />
  {/if}
{/if}

{#if notices.current}
  {@const n = notices.current}
  <div class="notice" role="status" in:rise={{ y: 12, duration: 260 }} out:rise={{ y: 12, duration: 180 }}>
    <Icon name="sparkle" size={15} />
    {n.text}
    {#if n.action}
      <button class="do" onclick={() => notices.act()}>{n.action.label}</button>
    {/if}
    <button class="ghost" onclick={() => notices.dismiss()} aria-label={tr('Dismiss')}><Icon name="close" size={13} /></button>
  </div>
{/if}

<style>
  .notice {
    position: fixed;
    left: 50%;
    bottom: 24px;
    translate: -50% 0;
    z-index: 60;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 16px;
    border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--border));
    border-radius: 999px;
    background: color-mix(in srgb, var(--surface) 92%, var(--accent));
    color: var(--text);
    font-size: 13px;
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.25);
    backdrop-filter: blur(10px);
  }

  .notice > :global(svg) {
    color: var(--accent);
  }

  .notice button {
    padding: 2px;
    margin-right: -6px;
    color: var(--muted);
  }

  .notice .do {
    padding: 3px 11px;
    margin-right: 2px;
    border: none;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
  }

  .app {
    display: grid;
    grid-template-columns: auto 1fr;
    height: 100%;
  }

  .app.with-detail {
    grid-template-columns: auto 1fr 360px;
  }

  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .topbar {
    display: flex;
    align-items: center;
    max-height: 64px;
    padding: 12px 28px 0;
    transition:
      max-height 460ms var(--calm),
      padding 460ms var(--calm),
      opacity 320ms var(--calm),
      translate 460ms var(--calm);
  }

  /* Hidden until Ctrl+K: it folds away, and slides back down when called. */
  .topbar.tucked {
    max-height: 0;
    padding-top: 0;
    opacity: 0;
    translate: 0 -10px;
    overflow: hidden;
  }

  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    width: min(560px, 100%);
    padding: 0 8px 0 14px;
    border-radius: 22px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--muted);
    transition:
      border-color 160ms ease,
      box-shadow 220ms var(--ease);
  }

  .search:focus-within,
  .search.active {
    border-color: var(--accent);
    box-shadow: 0 0 0 4px var(--accent-soft);
    color: var(--accent);
  }

  .search input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    padding: 9px 0;
    outline: none;
    color: var(--text);
  }

  .search input::-webkit-search-cancel-button {
    display: none;
  }

  .clear {
    padding: 4px;
    border-radius: 50%;
  }

  kbd {
    font-family: inherit;
    font-size: 11px;
    padding: 2px 6px;
    border-radius: 5px;
    border: 1px solid var(--border);
    color: var(--muted);
  }

  main {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  .view {
    position: absolute;
    inset: 0;
  }

  .scrim {
    position: fixed;
    inset: 0;
    z-index: 13;
    background: rgb(0 0 0 / 0.25);
    animation: fade 200ms ease both;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  .drawer {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 14;
    width: min(380px, 92vw);
    box-shadow: -20px 0 50px rgb(0 0 0 / 0.3);
  }

  .fatal {
    height: 100%;
    display: grid;
    place-items: center;
  }
</style>
