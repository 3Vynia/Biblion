<script lang="ts">
  // OPDS catalogs: a book server of the user's own (Calibre-Web, Komga,
  // Kavita, Suwayomi…) or any other they add. Biblion brings none. Nothing is
  // asked of any of them until catalogs are turned on and one is opened.
  import { onMount } from 'svelte'
  import BookCover from '../components/BookCover.svelte'
  import DownloadProgress from '../components/DownloadProgress.svelte'
  import Icon from '../components/Icon.svelte'
  import { api, errorMessage } from '../lib/api'
  import { catalogs } from '../lib/catalogs.svelte'
  import { confirm } from '../lib/dialog.svelte'
  import { downloads } from '../lib/downloads.svelte'
  import { formatBytes, languageName } from '../lib/format'
  import { tr, trn } from '../lib/i18n.svelte'
  import { rise } from '../lib/motion'
  import { nav } from '../lib/nav.svelte'
  import type { BookId, CatalogEntry, CatalogFile } from '../lib/types'

  let { onopen }: { onopen: (id: BookId) => void } = $props()

  const EXAMPLES = [
    ['Calibre-Web', 'http://192.168.1.20:8083/opds'],
    ['Komga', 'http://192.168.1.20:25600/opds/v1.2/catalog'],
    ['Kavita', 'http://192.168.1.20:5000/api/opds/…'],
    ['Suwayomi', 'http://192.168.1.20:4567/api/opds/v1.2'],
  ]

  let adding = $state(false)
  let form = $state({ name: '', url: '', user: '', password: '' })
  let saving = $state(false)
  let formError = $state<string | null>(null)
  let turnError = $state<string | null>(null)
  let words = $state('')
  /** Books of this page already in the library, by the address of the file. */
  let have = $state<Record<string, BookId>>({})
  let hasRoot = $state(true)

  const feed = $derived(catalogs.feed)
  const shelves = $derived(feed?.entries.filter((e) => !e.files.length && !e.others) ?? [])
  const books = $derived(feed?.entries.filter((e) => e.files.length || e.others) ?? [])
  const host = (url: string) => {
    try {
      return new URL(url).host
    } catch {
      return url
    }
  }
  const idOf = (e: CatalogEntry, f: CatalogFile) => JSON.stringify(catalogs.wanted(e, f))

  // What of this page is already here: asked once per page.
  $effect(() => {
    const list = books.flatMap((e) => e.files.map((f) => catalogs.wanted(e, f)))
    if (!list.length) return
    let gone = false
    api
      .catalogHave(list)
      .then((ids) => {
        if (gone) return
        const next: Record<string, BookId> = {}
        ids.forEach((id, i) => id !== null && (next[list[i].url] = id))
        have = next
      })
      .catch(() => {})
    return () => (gone = true)
  })

  function coverInSight(node: HTMLElement, url: string | null) {
    if (!url) return
    const observer = new IntersectionObserver(([e]) => (e.isIntersecting ? catalogs.wantCover(url) : catalogs.skipCover(url)), { rootMargin: '200px' })
    observer.observe(node)
    return {
      destroy() {
        observer.disconnect()
        catalogs.skipCover(url)
      },
    }
  }

  async function turnOn() {
    turnError = null
    try {
      await catalogs.set(true)
      if (!catalogs.list.length) adding = true
      else void catalogs.visit()
    } catch (e) {
      turnError = errorMessage(e)
    }
  }

  async function save(e: Event) {
    e.preventDefault()
    saving = true
    formError = null
    try {
      await catalogs.add(form.name, form.url, form.user, form.password)
      form = { name: '', url: '', user: '', password: '' }
      adding = false
    } catch (err) {
      formError = errorMessage(err)
    } finally {
      saving = false
    }
  }

  async function remove(id: string, name: string) {
    const ok = await confirm({
      title: tr('Remove “{name}”?', { name }),
      message: tr('Biblion forgets its address and login. The books you took from it stay in your library.'),
      confirmLabel: tr('Remove'),
      danger: true,
    })
    if (ok) await catalogs.remove(id).catch(() => {})
  }

  function get(e: CatalogEntry, f: CatalogFile) {
    void downloads.add('catalog', idOf(e, f), e.title || tr('Untitled'), f.size ?? 0)
  }

  function search(e: Event) {
    e.preventDefault()
    if (feed?.search && words.trim()) void catalogs.search(feed.search, words)
  }

  onMount(() => {
    void catalogs.visit()
    api
      .getRoots()
      .then((r) => (hasRoot = r.length > 0))
      .catch(() => {})
  })
</script>

<div class="screen">
  <header in:rise={{ y: 6 }}>
    <div>
      <span class="subtitle">{tr('Your servers')}</span>
      <h1>{tr('Catalogs')}</h1>
    </div>
    {#if catalogs.enabled && !adding}
      <button class="primary" onclick={() => ((adding = true), (formError = null))}><Icon name="plus" size={15} /> {tr('Add a catalog')}</button>
    {/if}
  </header>

  {#if !catalogs.enabled}
    <div class="intro" in:rise={{ y: 10 }}>
      <div class="glow"><Icon name="globe" size={40} strokeWidth={1.4} /></div>
      <h2>{tr('Book catalogs (OPDS)')}</h2>
      <p>{tr('Open the books of a server you use, such as Calibre-Web, Komga, Kavita or Suwayomi, or of any site that offers an OPDS catalog. Browse it, search it, and add what you want to your library.')}</p>
      <p class="hint">{tr('Biblion brings no catalogs: you add them. Only the servers you add are contacted, with the login you give them. You can turn it off in Settings.')}</p>
      <button class="primary" onclick={turnOn}>{tr('Turn on catalogs')}</button>
      {#if turnError}<p class="error">{turnError}</p>{/if}
    </div>
  {:else}
    <div class="layout">
      <nav class="rail" aria-label={tr('Catalogs')}>
        {#each catalogs.list as c (c.id)}
          <div class="station" class:on={catalogs.current === c.id}>
            <button class="pick" onclick={() => catalogs.open(c.id)} aria-current={catalogs.current === c.id ? 'page' : undefined}>
              <span class="mark">{c.name.slice(0, 1).toUpperCase()}</span>
              <span class="words"><strong>{c.name}</strong><small>{host(c.url)}{c.user ? ` · ${c.user}` : ''}</small></span>
            </button>
            <button class="ghost bin" onclick={() => remove(c.id, c.name)} aria-label={tr('Remove “{name}”', { name: c.name })} title={tr('Remove')}><Icon name="trash" size={14} /></button>
          </div>
        {:else}
          <p class="hint none">{tr('No catalogs yet.')}</p>
        {/each}
      </nav>

      <main class="body">
        {#if adding}
          <form class="add" onsubmit={save} in:rise={{ y: 8 }} aria-label={tr('Add a catalog')}>
            <h2>{tr('Add a catalog')}</h2>
            <div class="fields">
              <label class="wide">
                <span>{tr('Address')}</span>
                <input bind:value={form.url} required placeholder="https://…/opds" spellcheck="false" autocomplete="off" />
              </label>
              <label>
                <span>{tr('Name')} <small>{tr('(optional)')}</small></span>
                <input bind:value={form.name} maxlength="60" placeholder={tr('Its own, if empty')} />
              </label>
              <label>
                <span>{tr('User')} <small>{tr('(if it asks)')}</small></span>
                <input bind:value={form.user} autocomplete="off" spellcheck="false" />
              </label>
              <label>
                <span>{tr('Password')}</span>
                <input bind:value={form.password} type="password" autocomplete="off" disabled={!form.user.trim()} />
              </label>
            </div>
            <details class="examples">
              <summary>{tr('Where to find the address')}</summary>
              <ul>
                {#each EXAMPLES as [name, url] (name)}<li><strong>{name}</strong> <code>{url}</code></li>{/each}
              </ul>
              <p class="hint">{tr('Kavita puts your API key in the address: copy it from its settings. Plain http only works for a server on your own network; elsewhere, use https.')}</p>
            </details>
            <p class="hint">{tr('The password stays on this computer, in Biblion’s settings.')}</p>
            {#if formError}<p class="error" role="alert">{formError}</p>{/if}
            <div class="actions">
              <button type="button" onclick={() => (adding = false)}>{tr('Cancel')}</button>
              <button class="primary" type="submit" disabled={saving || !form.url.trim()}>{saving ? tr('Opening it…') : tr('Add')}</button>
            </div>
          </form>
        {/if}

        {#if catalogs.current}
          <div class="bar">
            <ol class="trail" aria-label={tr('Where you are')}>
              {#each catalogs.trail as f, i (i)}
                <li>
                  {#if i < catalogs.trail.length - 1}
                    <button class="crumb" onclick={() => catalogs.back(i)}>{i === 0 ? catalogs.catalog?.name : f.title || tr('Page')}</button>
                    <Icon name="chevronRight" size={13} />
                  {:else}
                    <span class="crumb here" aria-current="page">{i === 0 ? catalogs.catalog?.name : f.title || tr('Page')}</span>
                  {/if}
                </li>
              {/each}
            </ol>
            {#if feed?.search}
              <form class="find" onsubmit={search} role="search">
                <Icon name="search" size={15} />
                <input type="search" data-view-search bind:value={words} placeholder={tr('Search this catalog')} aria-label={tr('Search this catalog')} spellcheck="false" />
              </form>
            {/if}
          </div>

          {#if catalogs.error}
            <div class="empty">
              <Icon name="globe" size={30} />
              <p>{catalogs.error}</p>
              <button onclick={() => catalogs.current && (catalogs.trail.length ? catalogs.back(catalogs.trail.length - 1) : catalogs.open(catalogs.current))}>{tr('Try again')}</button>
            </div>
          {:else if catalogs.loading && !feed}
            <div class="empty"><span class="spinner" aria-label={tr('Loading')}></span></div>
          {:else if feed}
            <div class="page" class:dim={catalogs.loading}>
              {#if shelves.length}
                <div class="shelves">
                  {#each shelves as s, i (i)}
                    <button class="shelf" onclick={() => s.link && catalogs.follow(s.link)} in:rise={{ y: 8, delay: Math.min(i, 20) * 18 }}>
                      <span class="shelf-icon"><Icon name="collection" size={17} /></span>
                      <span class="words"><strong>{s.title}</strong>{#if s.summary}<small>{s.summary}</small>{/if}</span>
                      <Icon name="chevronRight" size={15} />
                    </button>
                  {/each}
                </div>
              {/if}

              {#if books.length}
                <ul class="books">
                  {#each books as b, i (i)}
                    {@const owned = b.files.map((f) => have[f.url]).find((x) => x !== undefined)}
                    {@const going = b.files.map((f) => downloads.find('catalog', idOf(b, f))).find((d) => d && d.state !== 'done')}
                    <li class="book" in:rise={{ y: 10, delay: Math.min(i, 20) * 20 }}>
                      <span class="cover" use:coverInSight={b.cover}>
                        <BookCover title={b.title} author={b.authors[0]} coverKey={null} src={b.cover ? catalogs.covers[b.cover] : null} />
                      </span>
                      <div class="about">
                        <strong class="title">{b.title}</strong>
                        {#if b.authors.length}<span class="by">{b.authors.join(', ')}</span>{/if}
                        {#if b.language || b.published}
                          <span class="facts">{[b.language ? languageName(b.language) : '', b.published?.slice(0, 4) ?? ''].filter(Boolean).join(' · ')}</span>
                        {/if}
                        {#if b.summary}<p class="summary">{b.summary}</p>{/if}
                      </div>
                      <div class="get">
                        {#if owned !== undefined}
                          <button class="primary" onclick={() => onopen(owned)}><Icon name="reading" size={15} /> {tr('Read')}</button>
                        {:else if going}
                          <DownloadProgress item={going} />
                        {:else if !b.files.length}
                          <span class="hint">{tr('Not in a format Biblion opens')}</span>
                        {:else if !hasRoot}
                          <button onclick={() => nav.go({ name: 'settings', panel: 'library' })}>{tr('Choose a folder first')}</button>
                        {:else}
                          {#each b.files as f (f.url)}
                            {@const done = downloads.find('catalog', idOf(b, f))?.state === 'done'}
                            <button class:primary={f === b.files[0]} disabled={done} onclick={() => get(b, f)} aria-label={tr('Add “{title}” as {format}', { title: b.title, format: f.format.toUpperCase() })}>
                              {#if done}<Icon name="check" size={14} />{:else}<Icon name="save" size={14} />{/if}
                              {f.format.toUpperCase()}
                              {#if f.size}<small>{formatBytes(f.size)}</small>{/if}
                            </button>
                          {/each}
                        {/if}
                      </div>
                    </li>
                  {/each}
                </ul>
              {/if}

              {#if !shelves.length && !books.length}
                <div class="empty">
                  <Icon name="books" size={30} />
                  <p>{tr('Nothing here.')}</p>
                </div>
              {/if}

              {#if feed.next}
                <button class="more" disabled={catalogs.more} onclick={() => catalogs.loadMore()}>{catalogs.more ? tr('Loading…') : tr('Show more')}</button>
              {/if}
              <p class="count">{trn(feed.entries.length, '{n} item', '{n} items')}</p>
            </div>
          {/if}
        {:else if !adding}
          <div class="empty">
            <Icon name="globe" size={34} strokeWidth={1.3} />
            <p>{tr('Add the address of a catalog to start.')}</p>
            <button class="primary" onclick={() => (adding = true)}>{tr('Add a catalog')}</button>
          </div>
        {/if}
      </main>
    </div>
  {/if}
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    container: catalogs / inline-size;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    justify-content: space-between;
    gap: 14px;
    padding: 22px 28px 14px;
  }

  .subtitle {
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
  }

  h1 {
    margin: 2px 0 0;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
  }

  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }

  .hint {
    margin: 0;
    font-size: 12.5px;
    color: var(--muted);
  }

  .error {
    margin: 0;
    color: var(--danger);
    font-size: 13px;
  }

  .intro {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    max-width: 480px;
    margin: auto;
    padding: 24px;
    text-align: center;
  }

  .intro h2,
  .intro p {
    margin: 0;
  }

  .intro .primary {
    margin-top: 10px;
  }

  .glow {
    display: grid;
    place-items: center;
    width: 120px;
    height: 120px;
    border-radius: 50%;
    color: var(--accent);
    background: radial-gradient(closest-side, color-mix(in srgb, var(--accent) 30%, transparent), transparent);
  }

  .layout {
    flex: 1;
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    gap: 18px;
    min-height: 0;
    padding: 0 28px 0;
  }

  /* The catalogs, each a station to tune into. */
  .rail {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    padding-bottom: 24px;
  }

  .none {
    padding: 8px 4px;
  }

  .station {
    position: relative;
    display: flex;
    align-items: center;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
  }

  .station.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 9%, var(--surface));
  }

  .pick {
    flex: 1;
    justify-content: flex-start;
    gap: 10px;
    min-width: 0;
    padding: 10px 6px 10px 10px;
    border: none;
    background: none;
    text-align: left;
  }

  .mark {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--accent);
    font-family: var(--serif);
    font-size: 17px;
    font-weight: 600;
  }

  .on .mark {
    background: var(--accent);
    color: var(--accent-text);
  }

  .words {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .words strong,
  .words small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .words strong {
    font-size: 13.5px;
  }

  .words small {
    font-size: 11.5px;
    color: var(--muted);
  }

  .bin {
    margin-right: 6px;
    padding: 6px;
    opacity: 0;
  }

  .station:hover .bin,
  .bin:focus-visible {
    opacity: 1;
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
    overflow-y: auto;
    padding-bottom: 32px;
  }

  .add {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px 20px;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--surface);
  }

  .add h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 19px;
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px 12px;
  }

  .fields label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .fields .wide {
    grid-column: 1 / -1;
  }

  .fields small {
    font-size: 11px;
    opacity: 0.8;
  }

  .examples summary {
    font-size: 12.5px;
    color: var(--accent);
    cursor: pointer;
  }

  .examples ul {
    margin: 8px 0;
    padding-left: 18px;
    font-size: 12.5px;
    line-height: 1.8;
  }

  .examples code {
    padding: 1px 6px;
    border-radius: 6px;
    background: var(--surface-2);
    font-size: 11.5px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .bar {
    position: sticky;
    top: 0;
    z-index: 2;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 4px 0 10px;
    background: var(--bg);
  }

  .trail {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--muted);
  }

  .trail li {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .crumb {
    max-width: 220px;
    overflow: hidden;
    padding: 4px 8px;
    border: none;
    border-radius: 8px;
    background: none;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  button.crumb:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .crumb.here {
    display: inline-block;
    color: var(--text);
    font-family: var(--serif);
    font-size: 17px;
    font-weight: 600;
  }

  .find {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 240px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface);
    color: var(--muted);
  }

  .find input {
    flex: 1;
    padding: 8px 0;
    border: none;
    background: none;
    outline: none;
  }

  .page {
    display: flex;
    flex-direction: column;
    gap: 16px;
    transition: opacity 0.2s ease;
  }

  .dim {
    opacity: 0.5;
  }

  .shelves {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 8px;
  }

  .shelf {
    justify-content: flex-start;
    gap: 10px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
    text-align: left;
  }

  .shelf:hover {
    border-color: var(--accent);
  }

  .shelf .words {
    flex: 1;
  }

  .shelf-icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--accent);
  }

  .books {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .book {
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr) auto;
    gap: 16px;
    align-items: start;
    padding: 12px;
    border-radius: 14px;
  }

  .book:hover {
    background: var(--surface);
  }

  .cover {
    display: block;
    width: 64px;
    aspect-ratio: 2 / 3;
  }

  .about {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .title {
    font-family: var(--serif);
    font-size: 16px;
    line-height: 1.25;
  }

  .by {
    font-size: 13px;
    color: var(--muted);
  }

  .facts {
    font-size: 12px;
    color: var(--muted);
  }

  .summary {
    display: -webkit-box;
    margin: 4px 0 0;
    overflow: hidden;
    font-size: 12.5px;
    line-height: 1.5;
    color: color-mix(in srgb, var(--text) 80%, transparent);
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .get {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
    max-width: 260px;
  }

  .get button {
    font-size: 12.5px;
  }

  .get small {
    font-size: 11px;
    opacity: 0.75;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 60px 20px;
    color: var(--muted);
    text-align: center;
  }

  .empty p {
    margin: 0;
    max-width: 420px;
  }

  .more {
    align-self: center;
  }

  .count {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
    text-align: center;
  }

  .spinner {
    width: 26px;
    height: 26px;
    border: 3px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      rotate: 1turn;
    }
  }

  /* By the room the screen has, not the window: the sidebar and the book
     panel take their share first. */
  @container catalogs (max-width: 900px) {
    .fields {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @container catalogs (max-width: 720px) {
    /* One column that scrolls as a whole, the catalogs a row of chips. */
    .layout {
      display: flex;
      flex-direction: column;
      gap: 14px;
      overflow-y: auto;
      padding: 0 18px;
    }

    .rail {
      flex: none;
      flex-direction: row;
      gap: 8px;
      overflow-x: auto;
      overflow-y: hidden;
      padding: 2px 0 6px;
      scrollbar-width: thin;
      scroll-snap-type: x proximity;
    }

    .rail:has(.none) {
      display: none;
    }

    .station {
      flex: none;
      max-width: 260px;
      scroll-snap-align: start;
    }

    .bin {
      opacity: 1;
    }

    .body {
      flex: none;
      overflow: visible;
    }

    .find {
      flex: 1 1 100%;
      min-width: 0;
    }

    header {
      padding-inline: 18px;
    }

    .fields {
      grid-template-columns: minmax(0, 1fr);
    }

    .book {
      grid-template-columns: 56px minmax(0, 1fr);
    }

    .get {
      grid-column: 2;
      justify-content: flex-start;
    }
  }

</style>
