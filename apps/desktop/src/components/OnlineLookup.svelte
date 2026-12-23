<script lang="ts">
  // Finds a book in every online source at once (Open Library, AniList) and
  // lets the user pick, field by field, what to take from it. Nothing changes
  // until they confirm.
  import { formatList, tr, trn } from '../lib/i18n.svelte'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { onDestroy, onMount, untrack } from 'svelte'
  import BookCover from './BookCover.svelte'
  import Icon from './Icon.svelte'
  import { api, errorMessage } from '../lib/api'
  import { confirm, dialog } from '../lib/dialog.svelte'
  import { embedding } from '../lib/embed.svelte'
  import { formatCount, formatPublished, isComic, languageName, plainText } from '../lib/format'
  import { library } from '../lib/library.svelte'
  import { applyChanges, authorsFromSeries, proposedChanges, issueNumber, mergeAnswers, rankCandidates, searchForms, type FieldId, type Issue } from '../lib/metadataMatch'
  import { rise } from '../lib/motion'
  import { onlineComics } from '../lib/onlineMetadata.svelte'
  import type { Book, MdCandidate, MdDetails, SourceResults } from '../lib/types'

  interface Props {
    book: Book
    onclose: () => void
    ondone: (message: string) => void
  }

  let { book, onclose, ondone }: Props = $props()

  const m = $derived(book.metadata)
  // Comics also come as PDF, where a series is the only sign of it.
  const comic = $derived(isComic(book.format) || (book.format === 'pdf' && !!m.series))
  // The search starts from what the book has; the user can change it.
  const start = untrack(() => book.metadata)
  let title = $state(start.title ?? '')
  let author = $state(start.authors[0] ?? '')
  let isbn = $state(start.isbn ?? start.identifiers?.find((i) => i.scheme === 'isbn')?.value ?? '')

  let searching = $state(false)
  let searchError = $state<string | null>(null)
  let answers = $state<SourceResults[] | null>(null)
  let only = $state<string | null>(null)
  let picked = $state<MdCandidate | null>(null)
  let work = $state<MdDetails | null>(null)
  let workState = $state<'loading' | 'done' | 'failed'>('loading')
  let workError = $state<string | null>(null)
  let chosen = $state(new Set<FieldId>())
  let useCover = $state(false)
  let saving = $state(false)
  /** The other books of its series, and whether they get these details too. */
  let others = $state<number[]>([])
  /** Who made them, as far as the library knows. */
  let issues: Issue[] = []
  /** The source lacked the authors, and these are the ones of its neighbours. */
  let borrowed = $state(false)
  let wholeSeries = $state(false)
  let intoFiles = $state(false)
  /** Books of the series looked at so far, while it is filled in. */
  let filling = $state<number | null>(null)
  let saveError = $state<string | null>(null)

  let box: HTMLDivElement
  let firstField: HTMLInputElement

  // ── Cover previews, fetched one by one and kept as blob URLs ──
  let covers = $state<Record<string, string | 'none'>>({})
  const urls: string[] = []
  let alive = true

  async function loadCovers(list: MdCandidate[]) {
    for (const c of list) {
      if (!alive) return
      const id = c.cover
      if (!id || covers[id]) continue
      try {
        const bytes = await api.mdCover(id)
        const url = URL.createObjectURL(new Blob([bytes], { type: 'image/jpeg' }))
        urls.push(url)
        covers[id] = url
      } catch {
        covers[id] = 'none'
      }
    }
  }

  onDestroy(() => {
    alive = false
    urls.forEach((u) => URL.revokeObjectURL(u))
  })

  async function search(e?: Event) {
    e?.preventDefault()
    if (searching || (!title.trim() && !author.trim() && !isbn.trim())) return
    searching = true
    searchError = null
    picked = null
    try {
      // What the user typed is tried as it is; a title of the library, without
      // its volume. Sources with nothing get a shorter title.
      const typed = title.trim()
      const forms = searchForms(typed, m.series, book.path)
      let found: SourceResults[] | null = null
      for (const form of e ? new Set([typed, ...forms]) : forms.length ? forms : [typed]) {
        const before = found
        found = mergeAnswers(before, await api.mdSearch(form, author, isbn, comic))
        if (!alive) return
        if (found.some((r) => r.candidates.length && !before?.find((b) => b.source === r.source)?.candidates.length)) title = form
        if (found.every((r) => r.candidates.length)) break
      }
      answers = found ?? []
      only = null
      // Covers of the best matches first.
      loadCovers(rankCandidates(answers, title, author))
      const failed = answers.filter((a) => a.error)
      if (failed.length === answers.length && failed.length) searchError = failed[0].error
    } catch (err) {
      searchError = errorMessage(err)
      answers = null
    } finally {
      searching = false
    }
  }

  const ranked = $derived(answers ? rankCandidates(answers, title, author) : [])
  const results = $derived(answers ? ranked.filter((c) => !only || c.source === only) : null)
  const sourceLabel = (source: string) => answers?.find((a) => a.source === source)?.label ?? source

  async function allowComics() {
    try {
      await onlineComics.set(true)
    } catch (err) {
      searchError = errorMessage(err)
      return
    }
    await search()
  }

  async function pick(c: MdCandidate) {
    picked = c
    work = null
    borrowed = false
    workState = 'loading'
    useCover = !book.has_cover && !!c.cover
    chosen = new Set(proposedChanges(m, c, null).filter((ch) => ch.suggested).map((ch) => ch.field))
    try {
      const w = await api.mdDetails(c.source, c.key, issueNumber(m))
      if (picked !== c) return
      const before = new Set(proposedChanges(m, c, null).map((ch) => ch.field))
      if (c.issues != null && !w.authors?.length && !m.authors.length) {
        w.authors = authorsFromSeries(m.series_index, issues)
        borrowed = w.authors.length > 0
      }
      work = w
      workState = 'done'
      // What arrives now is suggested too; what was there, the user may have unticked.
      for (const ch of proposedChanges(m, c, w)) if (ch.suggested && (!before.has(ch.field) || ch.field === 'description' || ch.field === 'tags')) chosen.add(ch.field)
      chosen = new Set(chosen)
    } catch (err) {
      if (picked !== c) return
      workState = 'failed'
      workError = c.issues != null ? errorMessage(err) : null
    }
  }

  const changes = $derived(picked ? proposedChanges(m, picked, work) : [])
  const count = $derived(changes.filter((c) => chosen.has(c.field)).length + (useCover ? 1 : 0))

  function toggle(field: FieldId) {
    const next = new Set(chosen)
    if (next.has(field)) next.delete(field)
    else next.add(field)
    chosen = next
  }

  /** What a series shares. Each volume keeps its own title and cover. */
  const SHARED: FieldId[] = ['authors', 'published', 'publisher', 'description', 'tags']
  /** Those not unticked here. */
  const shared = $derived(SHARED.filter((f) => !changes.some((c) => c.field === f) || chosen.has(f)))
  const ready = $derived(count > 0 || (wholeSeries && shared.length > 0))
  /** Nothing new to take, but the details the book has can go into its file. */
  const onlyFiles = $derived(!ready && intoFiles)

  /** Issues have people, dates and stories of their own, so each is asked for. */
  const byIssue = $derived(picked?.issues != null)

  /**
   * Gives the rest of the series what each book lacks: how many changed, and
   * why it stopped early, if it did. Running it again goes on from there.
   */
  async function fillSeries(c: MdCandidate): Promise<{ changed: number; stopped: string | null }> {
    const changed = new Set<number>()
    let stopped: string | null = null
    /** Those whose authors the source does not have. */
    const unsigned: number[] = []
    const knows = (id: number, authors: string[]) => (issues = issues.map((i) => (i.id === id ? { ...i, authors } : i)))
    if (chosen.has('authors')) knows(book.id, changes.find((ch) => ch.field === 'authors')?.names ?? m.authors)
    // Ticked here, the whole series takes it, even over what a book has. A
    // date belongs to each volume, so it only fills a gap.
    const taken = shared.filter((f) => f !== 'published' && chosen.has(f))
    for (const [i, id] of others.entries()) {
      filling = i + 1
      const other = (await api.getBook(id)).metadata
      let its = work
      if (byIssue) {
        if (!taken.includes('authors') && other.authors.length && other.published && other.publisher) continue
        try {
          its = await api.mdDetails(c.source, c.key, issueNumber(other))
        } catch (err) {
          stopped = errorMessage(err)
          break
        }
        if (!other.authors.length && !its.authors?.length) unsigned.push(id)
      }
      const missing = proposedChanges(other, c, its).filter((ch) => shared.includes(ch.field) && (ch.suggested || taken.includes(ch.field)))
      if (!missing.length) continue
      await api.updateMetadata(id, applyChanges(other, missing, new Set(missing.map((ch) => ch.field))))
      changed.add(id)
      if (byIssue && missing.some((ch) => ch.field === 'authors')) knows(id, its?.authors ?? [])
    }
    // Now that more of the series is known. Each is decided from what the
    // source said, and not from the others decided here.
    const said = issues
    for (const id of shared.includes('authors') ? unsigned : []) {
      const authors = authorsFromSeries(said.find((i) => i.id === id)?.index ?? null, said)
      if (!authors.length) continue
      await api.updateMetadata(id, { ...(await api.getBook(id)).metadata, authors: [...authors] })
      changed.add(id)
    }
    return { changed: changed.size, stopped }
  }

  async function apply() {
    if (!picked || saving) return
    if (onlyFiles) {
      // It asks before writing, and shows its progress at the bottom.
      void embedding.start([book.id, ...(wholeSeries ? others : [])])
      onclose()
      return
    }
    if (!ready) return
    const names = [...(useCover ? [tr('cover')] : []), ...changes.filter((c) => chosen.has(c.field)).map((c) => tr(c.label).toLowerCase())]
    const list = formatList(names)
    const ok = await confirm({
      title: tr('Update “{title}”?', { title: m.title ?? tr('this book') }),
      message: [
        count ? tr('Its {list} will come from {source}. The book file itself is not changed, and Biblion keeps these details after a rescan.', { list, source: sourceLabel(picked.source) }) : '',
        wholeSeries
          ? byIssue
            ? trn(others.length, 'The other book of “{series}” gets its own version of what you ticked, and what it lacks: its authors, date, publisher and subjects. Its title and cover stay.', 'The other {n} books of “{series}” get their own version of what you ticked, and what each one lacks: its authors, date, publisher and subjects. Their titles and covers stay.\n\nGrand Comics Database answers 30 searches an hour and each book takes one, so a long series is done in several goes: repeat this later and it carries on.', { series: m.series ?? '' })
            : trn(others.length, 'The other book of “{series}” gets what you ticked, and fills in what it lacks of author, year, description and subjects. Its title and cover stay.', 'The other {n} books of “{series}” get what you ticked, and each one fills in what it lacks of author, year, description and subjects. Their titles and covers stay.', { series: m.series ?? '' })
          : '',
      ]
        .filter(Boolean)
        .join('\n\n'),
      confirmLabel: tr('Update book'),
    })
    if (!ok) return
    saving = true
    saveError = null
    try {
      const fields = changes.filter((c) => chosen.has(c.field))
      if (fields.length) await api.updateMetadata(book.id, applyChanges(m, changes, chosen))
      if (useCover && picked.cover) await api.mdApplyCover(book.id, picked.cover)
      const filled = wholeSeries ? await fillSeries(picked) : { changed: 0, stopped: null }
      library.changed()
      if (intoFiles) void embedding.start([book.id, ...(wholeSeries ? others : [])])
      if (wholeSeries) ondone([trn(filled.changed + (count ? 1 : 0), 'Updated {n} book from {source}', 'Updated {n} books from {source}', { source: sourceLabel(picked.source) }), filled.stopped].filter(Boolean).join('. '))
      else ondone(trn(count, 'Updated {n} detail from {source}', 'Updated {n} details from {source}', { source: sourceLabel(picked.source) }))
    } catch (err) {
      saveError = errorMessage(err)
    } finally {
      saving = false
      filling = null
    }
  }

  // Keys stay inside: Esc goes back or closes, Tab cycles through the window.
  function onKey(e: KeyboardEvent) {
    if (dialog.current) return
    if (e.key === 'Escape') {
      e.preventDefault()
      if (picked) picked = null
      else onclose()
    } else if (e.key === 'Tab') {
      const items = [...box.querySelectorAll<HTMLElement>('button:not(:disabled), input, [tabindex="0"]')]
      const i = items.indexOf(document.activeElement as HTMLElement)
      const next = e.shiftKey ? (i <= 0 ? items.length - 1 : i - 1) : i === items.length - 1 ? 0 : i + 1
      e.preventDefault()
      items[next]?.focus()
    }
    e.stopPropagation()
  }

  // The button that was pressed goes away with its screen. Without this the keys
  // would go to the library behind.
  $effect(() => {
    void picked
    if (!box.contains(document.activeElement) && !dialog.current) box.focus()
  })

  function portal(node: HTMLElement) {
    document.body.appendChild(node)
    return { destroy: () => node.remove() }
  }

  onMount(() => {
    firstField?.focus()
    firstField?.select()
    onlineComics.load().then(() => search())
    if (m.series)
      api
        .listBooks({ series: m.series, sort: 'series', offset: 0, limit: 500 })
        .then((p) => {
          others = p.items.filter((b) => b.id !== book.id).map((b) => b.id)
          issues = p.items.map((b) => ({ id: b.id, index: b.series_index, authors: b.authors }))
        })
        .catch(() => {})
  })

  const meta = (c: MdCandidate) =>
    [
      c.year,
      c.issues ? trn(c.issues, '{n} issue', '{n} issues') : null,
      c.issues != null && c.languages[0] ? languageName(c.languages[0]) : null,
      c.volumes ? trn(c.volumes, '{n} volume', '{n} volumes') : null,
      c.editions > 1 ? trn(c.editions, '{n} edition', '{n} editions') : null,
      c.pages ? trn(c.pages, '{n} page', '{n} pages') : null,
    ]
      .filter(Boolean)
      .join(' · ')
</script>

<div use:portal>
  <div class="backdrop" role="presentation" onclick={onclose}></div>
  <div
    class="lookup"
    role="dialog"
    aria-modal="true"
    aria-labelledby="lookup-title"
    tabindex="-1"
    bind:this={box}
    onkeydown={onKey}
    in:rise={{ y: 16, scale: 0.98, duration: 260 }}
  >
    <header>
      <div class="badge"><Icon name="globe" size={20} /></div>
      <div>
        <h2 id="lookup-title">{tr('Find details online')}</h2>
        <p>{comic && onlineComics.enabled ? tr('From Open Library, AniList and Grand Comics Database, all at once. Only what you type below is sent.') : tr('From Open Library and AniList, all at once. Only what you type below is sent.')}</p>
      </div>
      <button class="ghost close" onclick={onclose} aria-label={tr('Close')}><Icon name="close" size={18} /></button>
    </header>

    <form class="query" onsubmit={search}>
      <label class="title-field">
        <span>{tr('Title')}</span>
        <input bind:this={firstField} bind:value={title} spellcheck="false" />
      </label>
      <label>
        <span>{tr('Author')}</span>
        <input bind:value={author} spellcheck="false" />
      </label>
      <label class="isbn-field">
        <span>ISBN</span>
        <input bind:value={isbn} spellcheck="false" inputmode="numeric" />
      </label>
      <button class="primary" type="submit" disabled={searching}>
        <Icon name="search" size={15} />
        {searching ? tr('Searching…') : tr('Search')}
      </button>
    </form>

    <div class="body">
      {#if !picked && comic && !onlineComics.enabled}
        <div class="offer">
          <p>{tr('For American and European comics, Biblion can also ask the Grand Comics Database (comics.org). Only the title is sent.')}</p>
          <button onclick={allowComics} disabled={searching}>{tr('Turn on and search')}</button>
        </div>
      {/if}
      {#if picked}
        {@const c = picked}
        <div class="compare" in:rise={{ y: 8, duration: 220 }}>
          <button class="back ghost" onclick={() => (picked = null)}><Icon name="chevron-left" size={15} /> {tr('All results')}</button>

          <div class="covers">
            <figure>
              <div class="cover-frame"><BookCover title={m.title ?? ''} author={m.authors[0]} coverKey={book.cover_key} lazy={false} /></div>
              <figcaption>{tr('Now')}</figcaption>
            </figure>
            <span class="arrow" class:on={useCover} aria-hidden="true"><Icon name="chevron-right" size={22} /></span>
            <figure>
              <div class="cover-frame new" class:on={useCover}>
                {#if c.cover && covers[c.cover] && covers[c.cover] !== 'none'}
                  <img src={covers[c.cover]} alt={tr('Cover from {source}', { source: sourceLabel(c.source) })} />
                {:else if c.cover && !covers[c.cover]}
                  <span class="shimmer"></span>
                {:else}
                  <span class="no-cover">{tr('No cover')}</span>
                {/if}
              </div>
              <label class="check" class:disabled={!c.cover || covers[c.cover] === 'none'}>
                <input type="checkbox" bind:checked={useCover} disabled={!c.cover || covers[c.cover] === 'none'} />
                <span class="box"><Icon name="check" size={12} strokeWidth={3} /></span>
                {tr('Use this cover')}
              </label>
            </figure>
          </div>

          <div class="fields">
            <div class="tags-row">
              <span class="src {c.source}">{sourceLabel(c.source)}</span>
              {#if c.kind}<span class="kind">{c.kind}</span>{/if}
              {#if c.url}
                <button class="ghost open-src" onclick={() => c.url && openUrl(c.url)}>{tr('View on {source}', { source: sourceLabel(c.source) })} <Icon name="chevron-right" size={12} /></button>
              {/if}
            </div>
            <h3>{c.title}{#if c.authors.length}<span class="h-by">{c.authors.join(', ')}</span>{/if}</h3>
            {#each changes as ch, i (ch.field)}
              {@const on = chosen.has(ch.field)}
              <label class="field" class:on style:animation-delay="{i * 40}ms">
                <input type="checkbox" checked={on} onchange={() => toggle(ch.field)} />
                <span class="box"><Icon name="check" size={12} strokeWidth={3} /></span>
                <span class="field-text">
                  <span class="field-label">{tr(ch.label)}</span>
                  {#if ch.field === 'authors' && borrowed}<span class="was">{tr('{source} does not have them for this issue. These are the ones of the issues next to it in your library.', { source: sourceLabel(c.source) })}</span>{/if}
                  {#if ch.field === 'tags'}
                    <span class="chips">
                      {#each m.tags as t (t)}<span class="chip">{t}</span>{/each}
                      {#each ch.added ?? [] as t (t)}<span class="chip new">+ {t}</span>{/each}
                    </span>
                  {:else}
                    {#if ch.current}<span class="was" class:struck={on}>{ch.field === 'description' ? plainText(ch.current) : ch.field === 'published' ? formatPublished(ch.current) : ch.current}</span>{/if}
                    <span class="next" class:long={ch.field === 'description'} class:replaces={!!ch.current}>{ch.field === 'published' ? formatPublished(ch.next) : ch.next}</span>
                  {/if}
                </span>
              </label>
            {:else}
              {#if workState === 'done' && (c.issues == null || m.authors.length)}
                <p class="nothing"><Icon name="check" size={16} /> {c.cover ? tr('This book already has everything {source} knows about it, apart from the cover.', { source: sourceLabel(c.source) }) : tr('This book already has everything {source} knows about it.', { source: sourceLabel(c.source) })}</p>
              {/if}
            {/each}
            {#if c.issues != null && workState === 'done'}
              {#if !work?.authors?.length && !m.authors.length}
                <p class="hint">{tr('{source} does not have the authors of this issue yet.', { source: sourceLabel(c.source) })}</p>
              {/if}
              {#if !work?.description && !m.description?.trim()}
                <p class="hint">{tr('{source} has no description of this issue. Open Library may have the one of its volume: look for it in all results.', { source: sourceLabel(c.source) })}</p>
              {/if}
            {/if}
            {#if workState === 'loading'}
              <div class="field loading"><span class="shimmer"></span></div>
            {:else if workState === 'failed'}
              <p class="hint">{workError ?? tr('The description and subjects could not be loaded.')}</p>
            {/if}
            {#if c.issues != null && others.length + 1 > c.issues}
              <p class="hint">{trn(c.issues, 'This series has {n} issue, fewer than yours. Check that it is the same edition.', 'This series has {n} issues, fewer than yours. Check that it is the same edition.')}</p>
            {/if}
          </div>
        </div>
      {:else if searching && !answers}
        <div class="grid">
          {#each Array(6) as _, i (i)}<div class="result skeleton"><span class="shimmer"></span></div>{/each}
        </div>
      {:else if searchError}
        <div class="empty">
          <Icon name="globe" size={28} />
          <p>{searchError}</p>
          <button onclick={() => search()}>{tr('Try again')}</button>
        </div>
      {:else if answers && ranked.length === 0}
        <div class="empty">
          <Icon name="search" size={28} />
          <p>{tr('Nothing found. Try a shorter title, or only the author’s last name.')}</p>
        </div>
      {:else if results}
        <div class="sources">
          <button class:on={!only} onclick={() => (only = null)}>{tr('All')} <span>{ranked.length}</span></button>
          {#each answers ?? [] as a (a.source)}
            <button class:on={only === a.source} class:failed={!!a.error} disabled={!!a.error} title={a.error ?? undefined} onclick={() => (only = a.source)}>
              <span class="dot {a.source}"></span>{a.label} <span>{a.error ? '!' : a.candidates.length}</span>
            </button>
          {/each}
          <span class="pick-hint">{tr('Pick the one that is this book.')}</span>
        </div>
        {#each (answers ?? []).filter((a) => a.error) as a (a.source)}
          <p class="source-error"><Icon name="globe" size={13} /> {a.error}</p>
        {/each}
        <div class="grid" class:dim={searching}>
          {#each results as c, i (c.source + c.key)}
            <button class="result" onclick={() => pick(c)} in:rise={{ y: 10, delay: i * 35, duration: 240 }}>
              <span class="thumb">
                {#if c.cover && covers[c.cover] && covers[c.cover] !== 'none'}
                  <img src={covers[c.cover]} alt="" />
                {:else if c.cover && !covers[c.cover]}
                  <span class="shimmer"></span>
                {:else}
                  <Icon name="reading" size={20} />
                {/if}
              </span>
              <span class="result-text">
                <span class="tags-row">
                  <span class="src {c.source}">{sourceLabel(c.source)}</span>
                  {#if c.kind}<span class="kind">{c.kind}</span>{/if}
                </span>
                <strong>{c.title}</strong>
                {#if c.alt_titles[0]}<span class="alt">{c.alt_titles[0]}</span>{/if}
                {#if c.issues != null && c.publishers[0]}<span class="by">{c.publishers[0]}</span>{/if}
                {#if c.authors.length}<span class="by">{c.authors.slice(0, 2).join(', ')}</span>{/if}
                <span class="meta">{meta(c)}</span>
                {#if c.subjects.length}
                  <span class="chips">{#each c.subjects.slice(0, 3) as t (t)}<span class="chip">{t}</span>{/each}</span>
                {/if}
              </span>
            </button>
          {/each}
        </div>
      {/if}
    </div>

    {#if picked}
      {#if others.length || isComic(book.format)}
        <div class="extras">
          {#if others.length}
            <label class="check">
              <input type="checkbox" bind:checked={wholeSeries} />
              <span class="box"><Icon name="check" size={12} strokeWidth={3} /></span>
              {trn(others.length, 'Also the other book of “{series}”', 'Also the other {n} books of “{series}”', { series: m.series ?? '' })}
            </label>
          {/if}
          {#if isComic(book.format)}
            <label class="check">
              <input type="checkbox" bind:checked={intoFiles} />
              <span class="box"><Icon name="check" size={12} strokeWidth={3} /></span>
              {tr('Write them inside the files too')}
            </label>
          {/if}
        </div>
      {/if}
      <footer>
        {#if saveError}<p class="error">{saveError}</p>{/if}
        <span class="selected">{count ? trn(count, '{n} change selected', '{n} changes selected') : onlyFiles ? tr('The details it has now go into the file') : tr('Nothing selected')}</span>
        <button onclick={onclose}>{tr('Cancel')}</button>
        <button class="primary" disabled={!(ready || onlyFiles) || saving} onclick={apply}>{saving ? (filling ? tr('Updating {n} of {total}…', { n: filling, total: others.length }) : tr('Updating…')) : onlyFiles ? tr('Write into the file…') : tr('Update book…')}</button>
      </footer>
    {/if}
  </div>
</div>

<style>
  .extras {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 26px;
    padding: 12px 24px;
    border-top: 1px solid var(--border);
  }

  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 30;
    background: rgb(0 0 0 / 0.45);
    backdrop-filter: blur(4px);
    animation: fade 200ms ease both;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  .lookup {
    outline: none;
    position: fixed;
    z-index: 31;
    top: 50%;
    left: 50%;
    translate: -50% -50%;
    display: flex;
    flex-direction: column;
    width: min(880px, calc(100vw - 32px));
    height: min(720px, calc(100vh - 48px));
    border-radius: 20px;
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: 0 30px 80px rgb(0 0 0 / 0.45);
    overflow: hidden;
    outline: none;
  }

  /* A soft glow of the accent behind the header. */
  .lookup::before {
    content: '';
    position: absolute;
    inset: -120px -80px auto;
    height: 260px;
    background: radial-gradient(closest-side, color-mix(in srgb, var(--accent) 22%, transparent), transparent);
    pointer-events: none;
  }

  header {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 20px 22px 14px;
  }

  .badge {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 13px;
    color: var(--accent-text);
    background: linear-gradient(140deg, var(--accent), color-mix(in srgb, var(--accent) 60%, #5a2d0c));
    box-shadow: 0 6px 18px color-mix(in srgb, var(--accent) 35%, transparent);
  }

  h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 21px;
  }

  header p {
    margin: 2px 0 0;
    font-size: 12.5px;
    color: var(--muted);
  }

  .close {
    margin-left: auto;
    align-self: flex-start;
    padding: 6px;
    border-radius: 50%;
  }

  .query {
    position: relative;
    display: grid;
    grid-template-columns: 2fr 1.4fr 1fr auto;
    gap: 10px;
    align-items: end;
    padding: 0 22px 16px;
    border-bottom: 1px solid var(--border);
  }

  .query label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 0;
    font-size: 11.5px;
    color: var(--muted);
  }

  .query input {
    padding: 8px 11px;
    border-radius: 9px;
    font-size: 13.5px;
    color: var(--text);
  }

  .query input:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .query button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
  }

  @media (max-width: 720px) {
    .query {
      grid-template-columns: 1fr 1fr;
    }
    .title-field {
      grid-column: 1 / -1;
    }
  }

  .body {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px 22px 22px;
  }

  .count {
    margin: 0 0 12px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 10px;
    transition: opacity 200ms ease;
  }

  .grid.dim {
    opacity: 0.5;
  }

  .result {
    display: flex;
    gap: 12px;
    padding: 10px;
    border-radius: 14px;
    border: 1px solid var(--border);
    background: var(--bg);
    text-align: left;
    transition:
      transform 220ms var(--ease),
      border-color 200ms ease,
      box-shadow 220ms ease;
  }

  .result:hover:not(:disabled),
  .result:focus-visible {
    transform: translateY(-2px);
    border-color: var(--accent);
    background: var(--bg);
    box-shadow: 0 10px 24px rgb(0 0 0 / 0.18);
  }

  .result.skeleton {
    height: 116px;
    padding: 0;
    overflow: hidden;
  }

  .thumb {
    flex-shrink: 0;
    display: grid;
    place-items: center;
    width: 62px;
    height: 94px;
    border-radius: 3px 6px 6px 3px;
    overflow: hidden;
    color: var(--muted);
    background: var(--surface-2);
    box-shadow: 0 3px 10px rgb(0 0 0 / 0.25);
  }

  .thumb img,
  .cover-frame img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    animation: fade 300ms ease both;
  }

  .sources {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-bottom: 12px;
  }

  .sources button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 11px;
    border-radius: 14px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .sources button span:last-child {
    font-variant-numeric: tabular-nums;
    opacity: 0.75;
  }

  .sources button.on {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
    background: var(--accent-soft);
    font-weight: 600;
  }

  .sources button.failed {
    opacity: 0.6;
  }

  .pick-hint {
    margin-left: auto;
    font-size: 12.5px;
    color: var(--muted);
  }

  .source-error {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: -4px 0 10px;
    font-size: 12px;
    color: var(--muted);
  }

  /* Each source keeps one colour, in the filter and on its results. */
  .dot,
  .src {
    --src: var(--muted);
  }

  .openlibrary {
    --src: #3b82f6;
  }

  .anilist {
    --src: #02a9ff;
  }

  .gcd {
    --src: #e0564a;
  }

  .offer {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 16px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--accent-soft);
  }

  .offer p {
    flex: 1;
    margin: 0;
    font-size: 13px;
    line-height: 1.45;
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--src);
  }

  .tags-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    margin-bottom: 3px;
  }

  .src,
  .kind {
    padding: 1px 7px;
    border-radius: 6px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.02em;
  }

  .src {
    color: var(--src);
    background: color-mix(in srgb, var(--src) 14%, transparent);
  }

  .src.openlibrary {
    --src: #5b8def;
  }

  .kind {
    color: var(--accent);
    background: var(--accent-soft);
  }

  .alt {
    font-size: 11.5px;
    color: var(--muted);
    font-style: italic;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .open-src {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-left: auto;
    padding: 2px 6px;
    font-size: 12px;
    color: var(--muted);
  }

  .result-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .result-text strong {
    font-family: var(--serif);
    font-size: 15px;
    line-height: 1.25;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .by {
    font-size: 12.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    font-size: 11.5px;
    color: var(--muted);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }

  .chip {
    padding: 1px 8px;
    border-radius: 10px;
    font-size: 11px;
    color: var(--muted);
    background: var(--surface-2);
  }

  .chip.new {
    color: var(--accent);
    background: var(--accent-soft);
    font-weight: 600;
  }

  .shimmer {
    display: block;
    width: 100%;
    height: 100%;
    background: linear-gradient(90deg, var(--surface-2), var(--bg), var(--surface-2));
    background-size: 200% 100%;
    animation: shimmer 1.2s linear infinite;
  }

  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 60px 20px;
    text-align: center;
    color: var(--muted);
  }

  .empty p {
    max-width: 360px;
    margin: 0;
    line-height: 1.5;
  }

  /* ── Compare ── */
  .compare {
    display: grid;
    grid-template-columns: 250px 1fr;
    grid-template-rows: auto 1fr;
    gap: 6px 26px;
  }

  .back {
    grid-column: 1 / -1;
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px 4px 4px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .covers {
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }

  figure {
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  figcaption {
    font-size: 12px;
    color: var(--muted);
    padding-top: 2px;
  }

  .cover-frame {
    display: grid;
    place-items: center;
    width: 104px;
    height: 156px;
    border-radius: 3px 7px 7px 3px;
    overflow: hidden;
    background: var(--surface-2);
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.3);
    transition:
      transform 300ms var(--ease),
      box-shadow 300ms ease;
  }

  .cover-frame.new.on {
    transform: scale(1.04) rotate(1.5deg);
    box-shadow:
      0 0 0 3px var(--accent),
      0 12px 30px rgb(0 0 0 / 0.35);
  }

  .no-cover {
    font-size: 12px;
    color: var(--muted);
  }

  .arrow {
    margin-top: 66px;
    color: var(--muted);
    transition:
      color 200ms ease,
      transform 300ms var(--ease);
  }

  .arrow.on {
    color: var(--accent);
    transform: translateX(3px);
  }

  .fields h3 {
    margin: 0 0 10px;
    font-family: var(--serif);
    font-size: 18px;
  }

  .fields h3 .h-by::before {
    content: '·';
    margin: 0 6px;
  }

  .fields h3 span {
    font-family: var(--font);
    font-size: 13px;
    font-weight: 400;
    color: var(--muted);
  }

  .field {
    display: flex;
    gap: 12px;
    padding: 12px;
    margin-bottom: 8px;
    border-radius: 12px;
    border: 1px solid var(--border);
    cursor: pointer;
    animation: rise-in 300ms var(--ease) both;
    transition:
      border-color 200ms ease,
      background 200ms ease;
  }

  @keyframes rise-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  .field.on {
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    background: color-mix(in srgb, var(--accent) 7%, transparent);
  }

  .field.loading {
    height: 74px;
    padding: 0;
    overflow: hidden;
    cursor: default;
  }

  input[type='checkbox'] {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }

  .box {
    flex-shrink: 0;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    border: 1.5px solid var(--muted);
    color: transparent;
    transition: all 180ms ease;
  }

  input:checked + .box {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--accent-text);
  }

  input:focus-visible + .box {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .field-text {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .field-label {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--muted);
  }

  .was {
    font-size: 12.5px;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    transition: opacity 200ms ease;
  }

  .was.struck {
    text-decoration: line-through;
    opacity: 0.6;
  }

  .next {
    font-size: 14px;
  }

  .next.replaces::before {
    content: '→ ';
    color: var(--accent);
    font-weight: 600;
  }

  .next.long {
    font-size: 13px;
    line-height: 1.55;
    white-space: pre-line;
    max-height: 9.3em;
    overflow-y: auto;
  }

  .check {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    cursor: pointer;
  }

  .check.disabled {
    opacity: 0.5;
    cursor: default;
  }

  .nothing {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--text);
    font-size: 13px;
  }

  .nothing :global(svg) {
    flex-shrink: 0;
    color: var(--accent);
  }

  .hint {
    font-size: 12.5px;
    color: var(--muted);
  }

  footer {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 22px;
    border-top: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg) 50%, var(--surface));
  }

  .selected {
    margin-right: auto;
    font-size: 12.5px;
    color: var(--muted);
  }

  footer .error {
    margin: 0;
    font-size: 12.5px;
  }

  @media (max-width: 720px) {
    .compare {
      grid-template-columns: 1fr;
    }
  }
</style>
