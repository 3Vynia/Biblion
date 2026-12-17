<script lang="ts">
  import Select from '../components/Select.svelte'
  import ViewSearch from '../components/ViewSearch.svelte'
  // Any list of books: a section (reading now, favourites…), an author, a
  // series, a collection, a format, or search results.
  import { msg, tr, trn } from '../lib/i18n.svelte'
  import { untrack } from 'svelte'
  import CoverGrid from '../components/CoverGrid.svelte'
  import FilterBar from '../components/FilterBar.svelte'
  import { deleteCollection, removeFromCollection, renameCollection } from '../lib/collections'
  import Icon from '../components/Icon.svelte'
  import { api, errorMessage } from '../lib/api'
  import { formatCount } from '../lib/format'
  import { library } from '../lib/library.svelte'
  import { rise } from '../lib/motion'
  import { fly } from 'svelte/transition'
  import { nav, shelfRoute, type BookFilter } from '../lib/nav.svelte'
  import { PageCache, type Fetcher } from '../lib/pageCache'
  import type { BookSummary, Media, SortBy } from '../lib/types'

  interface Props {
    title: string
    subtitle?: string
    filter: BookFilter
    sort?: SortBy
    /** Search text; when set, results are ranked by relevance by default. */
    text?: string
    /** Searches for something else, such as a suggested spelling. */
    onsearch?: (text: string) => void
    selectedId: number | null
    onselect: (book: BookSummary) => void
    onopen: (book: BookSummary) => void
  }

  let { title, subtitle, filter, sort: initialSort, text = '', onsearch, selectedId, onselect, onopen }: Props = $props()

  const SORTS: { value: SortBy; label: string }[] = [
    { value: 'title', label: msg('Title') },
    { value: 'author', label: msg('Author') },
    { value: 'series', label: msg('Series||one') },
    { value: 'added_desc', label: msg('Recently added') },
    { value: 'recently_read', label: msg('Recently read') },
  ]

  // The screen is recreated per route, so the initial sort is enough.
  let sort = $state<SortBy>(untrack(() => initialSort ?? 'title'))
  let useRelevance = $state(true)
  let version = $state(0)
  let grid = $state<CoverGrid>()
  /** Filters picked in the Filters panel, on top of the screen's own. */
  let extra = $state<BookFilter>({})
  /** Books or audiobooks, where a list can hold both. */
  let media = $state<Media | null>(null)
  const mixed = $derived(!filter.media && !filter.format && library.audiobooks > 0 && library.books > 0)
  const MEDIA: [Media | null, string][] = [
    [null, msg('All')],
    ['books', msg('Books')],
    ['audiobooks', msg('Audiobooks')],
  ]
  const onlyAudio = $derived(filter.media === 'audiobooks' || media === 'audiobooks')

  const nothing = $derived.by(() => {
    const searched = typed
    if (searched) return onlyAudio ? tr('No audiobooks match “{text}”.', { text: searched }) : tr('No books match “{text}”.', { text: searched })
    if (Object.keys(extra).length) return onlyAudio ? tr('No audiobooks match these filters.') : tr('No books match these filters.')
    return tr('Nothing here yet.')
  })

  // In a collection, books can be picked and taken out. A collection the
  // user made (not "To read") can also be renamed or deleted.
  const shelf = $derived(filter.shelf_id ? library.shelves.find((s) => s.id === filter.shelf_id) : undefined)
  const ownShelf = $derived(shelf && shelf.id !== library.toRead?.id ? shelf : undefined)

  let selecting = $state(false)
  let picked = $state(new Set<number>())
  let selectingAll = $state(false)

  function startSelecting() {
    picked = new Set()
    selecting = true
  }

  function stopSelecting() {
    selecting = false
    picked = new Set()
  }

  function toggle(book: BookSummary) {
    const next = new Set(picked)
    if (!next.delete(book.id)) next.add(book.id)
    picked = next
  }

  /** Picks every book of the current list (with filters), page by page. */
  async function selectAll() {
    if (total === null) return
    if (picked.size === total) {
      picked = new Set()
      return
    }
    selectingAll = true
    try {
      const ids = new Set<number>()
      const query = currentQuery()
      for (let offset = 0; offset < total; offset += 1000) {
        const page = await api.listBooks({ ...query, offset, limit: 1000 })
        page.items.forEach((b) => ids.add(b.id))
        if (page.items.length === 0) break
      }
      picked = ids
    } finally {
      selectingAll = false
    }
  }

  async function removePicked() {
    if (!shelf || picked.size === 0) return
    if (await removeFromCollection(shelf, [...picked])) stopSelecting()
  }

  function onKey(e: KeyboardEvent) {
    if (selecting && e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      stopSelecting()
    }
  }

  async function rename() {
    if (!ownShelf) return
    const name = await renameCollection(ownShelf)
    if (name) nav.jump(shelfRoute(ownShelf.id, name))
  }

  async function remove() {
    if (ownShelf && (await deleteCollection(ownShelf))) nav.jump({ name: 'collections' })
  }

  // ── Misspelled searches ──
  /** With this many books or fewer, the spelling is worth a second look. */
  const FEW = 5
  let correction = $state<{ from: string; text: string; total: number; replaces: boolean } | null>(null)
  let checked = $state('')
  // The screen's own search, when the library-wide one is not what is shown.
  const global = untrack(() => !!text.trim())
  let mine = $state('')
  let mineSoon = $state('')
  $effect(() => {
    const v = mine.trim()
    const t = setTimeout(() => (mineSoon = v), 180)
    return () => clearTimeout(t)
  })
  const typed = $derived(text.trim() || mineSoon)
  const fixed = $derived(correction?.from === typed ? correction : null)
  /** What is really searched: the corrected words when the typed ones find nothing. */
  const searched = $derived(fixed?.replaces ? fixed.text : typed)

  const effectiveSort = $derived<SortBy>(typed && useRelevance ? 'relevance' : sort)

  function currentQuery() {
    // Only set extra filters apply, so they never switch off the screen's own.
    const set = Object.fromEntries(Object.entries(extra).filter(([, v]) => v !== null && v !== undefined && v !== false))
    return { ...filter, ...(media && { media }), ...set, text: searched || null, sort: effectiveSort }
  }

  function fetcher(): Fetcher<BookSummary> {
    const query = currentQuery()
    return (offset, limit) => api.listBooks({ ...query, offset, limit })
  }

  // `untrack`: reset() calls this synchronously, possibly inside an effect.
  const cache = new PageCache<BookSummary>(untrack(fetcher), () => untrack(() => version++))
  const total = $derived.by(() => (void version, cache.total))
  const loadError = $derived.by(() => (void version, cache.error))

  // New query when the text or sort changes; refresh when books change.
  let firstRun = true
  $effect(() => {
    const f = fetcher()
    if (firstRun) {
      firstRun = false
      return
    }
    untrack(() => {
      cache.reset(f)
      grid?.scrollToTop()
    })
  })
  // Filters can also leave a search with no books: that is not a typo.
  const filtered = $derived(media !== null || Object.values(extra).some(Boolean))
  const suspicious = $derived(!!typed && !filtered && !fixed && total !== null && total <= FEW && checked !== typed)
  $effect(() => {
    if (!suspicious) return
    const [from, found] = [typed, total]
    api
      .correctSearch(from)
      .catch(() => null)
      .then((c) => {
        if (from !== typed) return
        if (c) correction = { from, ...c, replaces: found === 0 }
        checked = from
      })
  })
  let lastRevision = untrack(() => library.revision)
  $effect(() => {
    const r = library.revision
    if (r !== lastRevision) {
      lastRevision = r
      cache.refresh()
    }
  })
</script>

<svelte:window onkeydowncapture={onKey} />

<div class="books">
  <header in:rise={{ y: 6 }}>
    {#if nav.canGoBack}
      <button class="ghost back" onclick={() => nav.back()} aria-label={tr('Back')}><Icon name="chevronLeft" /></button>
    {/if}
    <div class="heading">
      <div class="titles">
        {#if subtitle}<span class="subtitle">{subtitle}</span>{/if}
        <h1>{searched && global ? tr('Results for “{searched}”', { searched }) : title}</h1>
      </div>
      <span class="count">
        {#if total !== null}{onlyAudio ? trn(total, '{n} audiobook', '{n} audiobooks') : trn(total, '{n} book', '{n} books')}{/if}
      </span>
    </div>
    {#if mixed}
      <div class="media" role="radiogroup" aria-label={tr('Show')}>
        {#each MEDIA as [id, label] (label)}
          <button role="radio" aria-checked={media === id} class:on={media === id} onclick={() => (media = id)}>{tr(label)}</button>
        {/each}
      </div>
    {/if}
    <div class="tools">
      {#if shelf && !selecting && (total ?? 0) > 0}
        <button class="ghost icon-btn" onclick={startSelecting} title={tr('Select books to remove')} aria-label={tr('Select books')}
          ><Icon name="select" size={16} /></button
        >
      {/if}
      {#if ownShelf && !selecting}
        <button class="ghost icon-btn" onclick={rename} title={tr('Rename collection')} aria-label={tr('Rename collection')}
          ><Icon name="edit" size={16} /></button
        >
        <button class="ghost icon-btn danger" onclick={remove} title={tr('Delete collection')} aria-label={tr('Delete collection')}
          ><Icon name="trash" size={16} /></button
        >
      {/if}
      {#if !global}<ViewSearch bind:value={mine} label={tr('Search in {name}', { name: title })} />{/if}
      <FilterBar base={filter} value={extra} onchange={(v) => (extra = v)} />
      <div class="sort">
        <Select
          label={tr('Sort')}
          inline
          value={typed && useRelevance ? 'relevance' : sort}
          options={[...(typed ? [{ value: 'relevance' as const, label: tr('Relevance') }] : []), ...SORTS.map((s) => ({ value: s.value, label: tr(s.label) }))]}
          onchange={(v) => {
            useRelevance = v === 'relevance'
            if (v !== 'relevance') sort = v
          }}
        />
      </div>
    </div>
  </header>

  {#if fixed}
    <p class="spelling" role="status" in:rise={{ y: 4, duration: 200 }}>
      {#if fixed.replaces}
        {tr('Nothing matches “{from}”. These are the results for', { from: fixed.from })} <strong>{fixed.text}</strong>.
      {:else}
        {tr('Did you mean')} <button class="link" onclick={() => (global ? onsearch?.(fixed.text) : (mine = fixed.text))}>{fixed.text}</button>? ({trn(fixed.total, '{n} book', '{n} books')})
      {/if}
    </p>
  {/if}

  <div class="content">
    {#if loadError && total === null}
      <div class="empty"><p class="error">{tr('Could not load books: {error}', { error: errorMessage(loadError) })}</p></div>
    {:else if total === 0 && suspicious}
      <!-- Checking the spelling before saying there is nothing. -->
    {:else if total === 0}
      <div class="empty" in:rise>
        <Icon name={typed ? 'search' : onlyAudio ? 'headphones' : 'books'} size={34} strokeWidth={1.4} />
        <p>
          {nothing}
        </p>
        {#if filter.media === 'audiobooks' && library.audiobooks === 0}
          <p>{tr('Choose the folder where you keep your audiobooks in Settings, under Library.')}</p>
          <button onclick={() => nav.go({ name: 'settings', panel: 'library' })}>{tr('Open Settings')}</button>
        {/if}
        {#if Object.values(extra).some(Boolean)}<button onclick={() => (extra = {})}>{tr('Clear filters')}</button>{/if}
      </div>
    {:else}
      <CoverGrid
        bind:this={grid}
        {cache}
        {version}
        {selectedId}
        audio={onlyAudio || filter.format === 'audio'}
        {onselect}
        {onopen}
        {selecting}
        {picked}
        ontoggle={toggle}
      />
    {/if}
  </div>

  {#if selecting}
    <div class="selection-bar" role="toolbar" aria-label={tr('Selection')} transition:fly={{ y: 40, duration: 260 }}>
      <span class="picked-count">
        <strong>{formatCount(picked.size)}</strong>
        {trn(picked.size, 'book selected', 'books selected')}
      </span>
      <button class="ghost" onclick={selectAll} disabled={selectingAll}>
        {picked.size === total && total ? tr('Select none') : selectingAll ? tr('Selecting…') : tr('Select all')}
      </button>
      <span class="divider"></span>
      <button class="ghost" onclick={stopSelecting}>{tr('Cancel')}</button>
      <button class="danger-btn" onclick={removePicked} disabled={picked.size === 0}>
        <Icon name="minus" size={15} strokeWidth={2.4} /> {tr('Remove from collection')}
      </button>
    </div>
  {/if}
</div>

<style>
  .spelling {
    margin: -4px 28px 10px;
    font-size: 13px;
    color: var(--muted);
  }

  .spelling strong {
    color: var(--text);
  }

  .spelling .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font-weight: 600;
    text-decoration: underline;
  }

  .books {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 14px;
    padding: 22px 28px 6px;
  }

  /* Title and count keep their room; the tools wrap below when narrow. */
  .heading {
    flex: 1 1 220px;
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }

  .media {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 999px;
    background: var(--surface-2);
  }

  .media button {
    padding: 4px 12px;
    border: none;
    border-radius: 999px;
    background: none;
    font-size: 13px;
    color: var(--muted);
  }

  .media button.on {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
    box-shadow: var(--shadow);
  }

  .tools {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
  }

  .back {
    padding: 6px;
    border-radius: 50%;
  }

  .titles {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .subtitle {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--accent);
  }

  h1 {
    margin: 0;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .count {
    flex-shrink: 0;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    padding-top: 6px;
  }

  .selection-bar {
    position: absolute;
    left: 50%;
    bottom: 22px;
    translate: -50% 0;
    z-index: 12;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 8px 8px 18px;
    border-radius: 16px;
    border: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface) 92%, transparent);
    backdrop-filter: blur(12px);
    box-shadow: var(--shadow-lift);
    white-space: nowrap;
  }

  .picked-count {
    color: var(--muted);
    margin-right: 6px;
    font-variant-numeric: tabular-nums;
  }

  .picked-count strong {
    color: var(--text);
  }

  .divider {
    width: 1px;
    height: 22px;
    background: var(--border);
  }

  .selection-bar button {
    border-radius: 10px;
    padding: 8px 14px;
  }

  .danger-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    color: #fff;
    background: var(--danger);
    border-color: var(--danger);
  }

  .danger-btn:hover:not(:disabled) {
    background: color-mix(in srgb, var(--danger) 85%, black);
  }

  .icon-btn {
    padding: 7px;
    border-radius: 8px;
    color: var(--muted);
  }

  .icon-btn.danger:hover:not(:disabled) {
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 12%, transparent);
  }

  .sort {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .content {
    flex: 1;
    min-height: 0;
  }

  .empty {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--muted);
  }
</style>
