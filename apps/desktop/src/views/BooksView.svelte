<script lang="ts">
  import Select from '../components/Select.svelte'
  import ViewSearch from '../components/ViewSearch.svelte'
  // Any list of books: a section (reading now, favourites…), an author, a
  // series, a collection, a format, or search results.
  import { msg, tr, trn } from '../lib/i18n.svelte'
  import { untrack } from 'svelte'
  import CoverGrid from '../components/CoverGrid.svelte'
  import FilterBar from '../components/FilterBar.svelte'
  import { bookActions, collectionEntries, manyEntries, manyTitle, oneEntries } from '../lib/bookActions.svelte'
  import { contextMenu } from '../lib/contextMenu.svelte'
  import { dialog } from '../lib/dialog.svelte'
  import { typing } from '../lib/shortcuts.svelte'
  import { deleteCollection, removeFromCollection, renameCollection } from '../lib/collections'
  import Icon from '../components/Icon.svelte'
  import AuthorHero from '../components/AuthorHero.svelte'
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
  let picked = $state.raw<ReadonlySet<number>>(new Set())
  let selectingAll = $state(false)
  /** Where a range starts: the last book clicked or picked. */
  let anchor: number | null = null
  /** Bumped whenever the selection starts over: slow answers that arrive
   *  after it (a long Shift range, Select all) are dropped, not mixed in. */
  let run = 0

  function startSelecting() {
    run++
    picked = new Set()
    anchor = null
    selecting = true
  }

  function stopSelecting() {
    run++
    selecting = false
    picked = new Set()
    anchor = null
    bandBase = null
  }

  function select(book: BookSummary, index: number) {
    anchor = index
    onselect(book)
  }

  async function toggle(book: BookSummary, index: number, range: boolean) {
    if (!selecting) startSelecting()
    const from = anchor
    anchor = index
    if (range && from !== null && from !== index) {
      const mine = run
      const ids = await idsBetween(Math.min(from, index), Math.max(from, index) + 1)
      if (mine !== run) return
      picked = new Set([...picked, ...ids])
      return
    }
    const next = new Set(picked)
    if (!next.delete(book.id)) next.add(book.id)
    picked = next
  }

  /** The books of the list from one place to another, loaded or not. */
  async function idsBetween(start: number, end: number) {
    const ids: number[] = []
    const query = currentQuery()
    for (let offset = start; offset < end; offset += 1000) {
      const page = await api.listBooks({ ...query, offset, limit: Math.min(1000, end - offset) })
      page.items.forEach((b) => ids.push(b.id))
      if (page.items.length === 0) break
    }
    return ids
  }

  // Books sent to the trash one by one leave the selection too.
  $effect(() => {
    const gone = bookActions.gone
    untrack(() => {
      if ([...picked].some((id) => gone.has(id))) picked = new Set([...picked].filter((id) => !gone.has(id)))
    })
  })

  const many = () => manyEntries([...picked], shelf, stopSelecting)

  /** On a picked book, for all of them; on another one, just for it. */
  function menuFor(e: MouseEvent, book: BookSummary, index: number) {
    if (selecting && picked.has(book.id) && picked.size > 1) contextMenu.open(e, manyTitle(picked.size), many())
    else contextMenu.open(e, book.title, oneEntries(book, { onopen, ondetails: onselect, onpick: () => toggle(book, index, false), shelf }))
  }

  /** Picks every book of the current list (with filters), page by page. */
  async function selectAll() {
    if (total === null || selectingAll) return
    if (picked.size === total) {
      picked = new Set()
      return
    }
    selectingAll = true
    const mine = run
    try {
      const ids = await idsBetween(0, total)
      if (mine === run) picked = new Set(ids)
    } finally {
      selectingAll = false
    }
  }

  // Dragging a box: what was picked before stays when Ctrl or Shift is held.
  let bandBase: ReadonlySet<number> | null = null
  function band(indexes: number[] | null, additive: boolean) {
    if (indexes === null) {
      bandBase = null
      return
    }
    if (bandBase === null) {
      if (!selecting) {
        run++
        selecting = true
        picked = new Set()
      }
      bandBase = additive ? picked : new Set()
    }
    const ids = indexes.map((i) => cache.get(i)?.id).filter((id): id is number => id !== undefined)
    picked = new Set([...bandBase, ...ids])
    if (indexes.length) anchor = indexes[indexes.length - 1]
  }

  async function trashPicked() {
    if (picked.size === 0) return
    if (await bookActions.trash([...picked])) stopSelecting()
  }

  async function removePicked() {
    if (!shelf || picked.size === 0) return
    if (await removeFromCollection(shelf, [...picked])) stopSelecting()
  }

  function onKey(e: KeyboardEvent) {
    if (contextMenu.current || dialog.current || bookActions.job) return
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 'a') {
      // Not over a book being read, nor while typing.
      if (typing(e) || !total || document.querySelector('[role="dialog"]')) return
      e.preventDefault()
      if (!selecting) startSelecting()
      if (picked.size !== total) void selectAll()
    } else if (selecting && e.key === 'Escape') {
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
      // Picked books may not be in the new list: acting on books you cannot
      // see is how mistakes happen.
      if (selecting) stopSelecting()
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
    {#if selecting}
      {@const none = picked.size === 0}
      <div class="select-bar" role="toolbar" aria-label={tr('Selection')} in:fly={{ y: -8, duration: 240 }}>
        <button class="sel-close" onclick={stopSelecting} title={tr('Stop selecting') + ' (Esc)'} aria-label={tr('Stop selecting')}><Icon name="close" size={17} /></button>
        <div class="sel-count" aria-live="polite">
          {#if none}
            <span class="sel-hint">{tr('Click the books you want, or drag across them.')}</span>
          {:else}
            <strong>{formatCount(picked.size)}</strong>
            <span>{trn(picked.size, 'book selected', 'books selected')}</span>
            {#if total}<span class="sel-of">{tr('of {total}', { total: formatCount(total) })}</span>{/if}
          {/if}
        </div>
        <button class="sel-link" onclick={selectAll} disabled={selectingAll || !total}>
          {picked.size === total && total ? tr('Select none') : selectingAll ? tr('Selecting…') : tr('Select all')}
        </button>
        <div class="sel-actions">
          <button
            class="sel-main"
            onclick={async (e) => {
              const at = e.currentTarget
              const items = await collectionEntries([...picked], stopSelecting)
              contextMenu.openAt(at, tr('Add to collection'), items)
            }}
            disabled={none}><Icon name="collection" size={16} /> <span>{tr('Add to collection')}</span></button
          >
          <button class="sel-icon" onclick={() => bookActions.favorite([...picked], true).then((ok) => ok && stopSelecting())} disabled={none} title={tr('Add to favourites')} aria-label={tr('Add to favourites')}><Icon name="heart" size={17} /></button>
          <button class="sel-icon" onclick={() => (bookActions.job = { kind: 'edit', ids: [...picked] })} disabled={none} title={tr('Edit details…')} aria-label={tr('Edit details…')}><Icon name="edit" size={17} /></button>
          {#if shelf}
            <button class="sel-icon danger" onclick={removePicked} disabled={none} title={tr('Remove from collection')} aria-label={tr('Remove from collection')}><Icon name="minus" size={17} strokeWidth={2.4} /></button>
          {/if}
          <button class="sel-icon danger" onclick={trashPicked} disabled={none} title={tr('Move to the trash…') + ' (Supr)'} aria-label={tr('Move to the trash…')}><Icon name="trash" size={17} /></button>
          <span class="sel-sep" aria-hidden="true"></span>
          <button class="sel-icon" onclick={(e) => contextMenu.openAt(e.currentTarget, manyTitle(picked.size), many())} disabled={none} title={tr('More actions')} aria-label={tr('More actions')}><Icon name="more" size={18} strokeWidth={3} /></button>
        </div>
      </div>
    {:else}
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
      {#if !selecting && (total ?? 0) > 0}
        <button class="pick-btn" onclick={startSelecting} title={tr('Select books') + ' (Ctrl+A)'} aria-label={tr('Select books')}
          ><Icon name="select" size={16} />{tr('Select')}</button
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
    {/if}
  </header>
  {#if filter.author_id != null && !global}<AuthorHero name={title} />{/if}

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
        onselect={select}
        {onopen}
        {selecting}
        {picked}
        ontoggle={toggle}
        onmenu={menuFor}
        onband={band}
        ondelete={trashPicked}
      />
    {/if}
  </div>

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

  /* While picking, the title row turns into the selection's own bar. */
  .select-bar {
    flex: 1 1 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
    min-height: 52px;
    padding: 6px 8px 6px 6px;
    border: 1px solid color-mix(in srgb, var(--accent) 30%, var(--border));
    border-radius: 16px;
    background: linear-gradient(100deg, color-mix(in srgb, var(--accent) 14%, var(--surface)), var(--surface) 60%);
    box-shadow: var(--shadow);
  }

  .select-bar button {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    border: none;
    background: transparent;
    color: var(--text);
  }

  .sel-close {
    justify-content: center;
    width: 38px;
    height: 38px;
    padding: 0;
    border-radius: 12px;
  }

  .sel-close:hover:not(:disabled),
  .sel-icon:hover:not(:disabled) {
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }

  .sel-count {
    display: flex;
    align-items: baseline;
    gap: 7px;
    min-width: 0;
    font-variant-numeric: tabular-nums;
  }

  .sel-count strong {
    font-size: 20px;
    font-weight: 700;
    color: var(--accent);
  }

  .sel-of,
  .sel-hint {
    color: var(--muted);
    font-size: 13px;
  }

  .sel-link {
    padding: 6px 10px;
    border-radius: 10px;
    color: var(--accent) !important;
    font-weight: 600;
  }

  .sel-link:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .sel-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
  }

  .sel-main {
    height: 38px;
    padding: 0 16px;
    border-radius: 12px;
    background: var(--accent) !important;
    color: var(--accent-text) !important;
    font-weight: 600;
    box-shadow: 0 4px 12px color-mix(in srgb, var(--accent) 30%, transparent);
  }

  .sel-main:hover:not(:disabled) {
    background: var(--accent-strong, var(--accent)) !important;
  }

  .sel-icon {
    justify-content: center;
    width: 38px;
    height: 38px;
    padding: 0;
    border-radius: 12px;
  }

  .sel-icon.danger {
    color: var(--danger) !important;
  }

  .sel-icon.danger:hover:not(:disabled) {
    background: color-mix(in srgb, var(--danger) 14%, transparent);
  }

  .select-bar button:disabled {
    opacity: 0.4;
    box-shadow: none;
  }

  .sel-sep {
    width: 1px;
    height: 22px;
    margin: 0 4px;
    background: var(--border);
  }

  .pick-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 12px;
    border-radius: 9px;
  }

  .pick-btn:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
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
