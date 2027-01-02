<script lang="ts">
  import Select from '../components/Select.svelte'
  // Finds free books (Project Gutenberg) or audiobooks (LibriVox), each in a
  // screen of its own, and adds them to the library. Nothing is asked for until
  // the source is turned on; then it opens with the most popular. Covers, only
  // those in sight.
  import { msg, tr, trn } from '../lib/i18n.svelte'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { onMount } from 'svelte'
  import { asObject } from '../lib/uiSettings.svelte'
  import BookCover from '../components/BookCover.svelte'
  import Icon from '../components/Icon.svelte'
  import { api, errorMessage } from '../lib/api'
  import { formatBytes, formatDuration, languageName, plainText } from '../lib/format'
  import DownloadProgress from '../components/DownloadProgress.svelte'
  import { downloads } from '../lib/downloads.svelte'
  import { free, SOURCES, TOPICS } from '../lib/free.svelte'
  import { rise } from '../lib/motion'
  import { nav } from '../lib/nav.svelte'
  import type { BookId, FreeBook, FreeDetails, FreeQuery, FreeSource } from '../lib/types'

  interface Props {
    source: FreeSource
    onopen: (id: BookId) => void
  }

  let { source, onopen }: Props = $props()

  const SORTS: { value: FreeQuery['sort']; label: string }[] = [
    { value: 'popular', label: msg('Most popular') },
    { value: 'newest', label: msg('Newest||books') },
    { value: 'title', label: msg('Title') },
  ]
  const LANGUAGES = ['en', 'es', 'fr', 'de', 'it', 'pt', 'nl', 'fi', 'ru', 'zh', 'la', 'ca']

  const info = $derived(SOURCES.find((s) => s.id === source)!)
  const find = $derived(free.searches[source])
  const audio = $derived(source === 'librivox')
  const isOn = $derived(free.on.includes(source))

  let picked = $state<FreeBook | null>(null)
  let details = $state<FreeDetails | null>(null)
  let detailsError = $state<string | null>(null)
  let turnError = $state<string | null>(null)
  let field = $state<HTMLInputElement>()

  /** LibriVox has audiobooks, shown the way chosen in Settings. */
  const drawn = $derived(asObject(audio))
  const cover = $derived(picked && free.cover(source, picked.id))
  const download = $derived(picked ? downloads.find(source, picked.id) : undefined)
  const ownedId = $derived(download?.book ?? details?.owned ?? null)

  /** Only the books on screen (or about to be) ask for their cover. */
  function coverInSight(node: HTMLElement, id: string) {
    const from = source
    const observer = new IntersectionObserver(
      ([e]) => (e.isIntersecting ? free.wantCover(from, id) : free.skipCover(from, id)),
      { rootMargin: '120px' },
    )
    observer.observe(node)
    return {
      destroy() {
        observer.disconnect()
        free.skipCover(from, id)
      },
    }
  }

  async function pick(b: FreeBook) {
    const still = () => picked?.id === b.id
    picked = b
    details = detailsError = null
    try {
      const d = await api.freeDetails(source, b.id)
      if (!still()) return
      details = d
    } catch (e) {
      if (still()) detailsError = errorMessage(e)
    }
  }

  /** Everything by an author. */
  function more(author: string) {
    find.text = author
    find.topic = null
    search()
  }

  function unpick() {
    picked = null
  }

  async function turnOn() {
    turnError = null
    try {
      await free.turn(source, true)
      find.begin()
      setTimeout(() => field?.focus())
    } catch (e) {
      turnError = errorMessage(e)
    }
  }

  function search(e?: Event) {
    e?.preventDefault()
    unpick()
    find.search()
  }

  onMount(() => void free.load().then(() => isOn && find.begin()))

  const filtered = $derived(!!(find.text || find.topic || find.language))
  function reset() {
    find.text = find.language = ''
    find.topic = null
    search()
  }
</script>

<div class="screen">
  <header in:rise={{ y: 6 }}>
    <span class="stamp" aria-hidden="true"><Icon name={audio ? 'headphones' : 'reading'} size={22} /></span>
    <div>
      <h1>{tr(info.title)}</h1>
      <p>{info.name} · {tr(info.what)}</p>
    </div>
  </header>

  {#if !isOn}
    <div class="intro" in:rise={{ y: 10 }}>
      <div class="glow"><Icon name={info.id === 'librivox' ? 'headphones' : 'reading'} size={40} strokeWidth={1.4} /></div>
      <h2>{info.name}</h2>
      <p>{tr(info.what)}</p>
      <p class="hint">{tr(info.sends)} {tr('This screen asks it for a list of books when you open it. No account, and nothing about you or your library. You can turn it off in Settings.')}</p>
      <button class="primary" onclick={() => turnOn()}>{tr('Turn on {name}', { name: info.name })}</button>
      {#if turnError}<p class="error">{turnError}</p>{/if}
    </div>
  {:else}
    <form onsubmit={search} in:rise={{ y: 6, delay: 40 }}>
      <label class="field">
        <Icon name="search" size={16} />
        <input bind:this={field} data-view-search bind:value={find.text} placeholder={tr('Title or author')} aria-label={tr('Title or author')} spellcheck="false" />
      </label>
      <Select
        label={tr('Language')}
        value={find.language}
        options={[{ value: '', label: tr('Any language') }, ...LANGUAGES.map((l) => ({ value: l, label: languageName(l) }))]}
        onchange={(v) => {
          find.language = v
          search()
        }}
      />
      <Select
        label={tr('Sort')}
        value={find.sort}
        options={SORTS.map((o) => ({ ...o, label: tr(o.label) }))}
        onchange={(v) => {
          find.sort = v
          search()
        }}
      />
      <button class="primary" type="submit" disabled={find.searching}>{tr('Search')}</button>
      <div class="topics" role="radiogroup" aria-label={tr('Subject')}>
        {#each [{ id: null, label: msg('Everything') }, ...TOPICS] as t (t.id)}
          <button type="button" role="radio" aria-checked={find.topic === t.id} class:on={find.topic === t.id} onclick={() => ((find.topic = t.id), search())}>{tr(t.label)}</button>
        {/each}
      </div>
    </form>

    <div class="body" class:split={picked}>
      <div class="results">
        {#if find.error}
          <div class="empty">
            <Icon name="globe" size={30} />
            <p>{find.error}</p>
            <button onclick={() => search()}>{tr('Try again')}</button>
          </div>
        {:else if !find.items.length && (find.searching || !find.shown)}
          <div class="grid" class:audio={drawn} role="status" aria-label={tr('Searching')}>
            {#each Array(12) as _, i (i)}<div class="ghost-book"><span class="sk ghost-cover" class:cd={drawn} style:animation-delay="{i * 70}ms"></span><span class="sk" style:width="80%" style:height="12px"></span><span class="sk" style:width="55%" style:height="10px"></span></div>{/each}
          </div>
        {:else if !find.items.length}
          <div class="empty">
            <Icon name="search" size={30} />
            <p>{tr('Nothing found. Try fewer words, or any language.')}</p>
            {#if filtered}<button class="primary" onclick={reset}>{tr('Clear the filters')}</button>{/if}
            <div class="authors" role="group" aria-label={tr('Authors to begin with')}>
              {#each info.authors as a (a)}<button onclick={() => more(a)}>{a}</button>{/each}
            </div>
          </div>
        {:else}
          <div class="grid" class:audio={drawn} class:dim={find.searching}>
            {#each find.items as b, i (b.id)}
              {@const d = downloads.find(source, b.id)}
              <button class="book" class:on={picked?.id === b.id} onclick={() => pick(b)} in:rise={{ y: 12, delay: (i % 25) * 22 }}>
                <span class="cover" class:audio-holder={drawn} use:coverInSight={b.id}><BookCover title={b.title} author={b.authors[0]} coverKey={null} src={free.cover(source, b.id)} audio={drawn} /></span>
                <strong>{b.title}</strong>
                <span class="by">{b.authors.slice(0, 2).join(', ')}</span>
                {#if d?.state === 'done'}
                  <span class="meta good"><Icon name="check" size={12} /> {tr('In your library')}</span>
                {:else if d && d.state !== 'failed'}
                  <span class="meta">{d.state === 'paused' ? tr('Paused') : tr('Downloading…')}</span>
                {:else if b.duration}
                  <span class="meta">{formatDuration(b.duration * 1000)}</span>
                {/if}
              </button>
            {/each}
          </div>
          {#if find.more}
            <button class="more" disabled={find.searching} onclick={() => find.search(true)}>{find.searching ? tr('Loading…') : tr('Show more')}</button>
          {/if}
        {/if}
      </div>

      {#if picked}
        {#key picked.id}
          <aside aria-label={tr('About this book')} in:rise={{ y: 14 }}>
            <button class="ghost close" onclick={unpick} aria-label={tr('Close')}><Icon name="close" size={16} /></button>
            <div class="big-cover" class:square={audio && !drawn && cover} class:audio-holder={drawn}>
              {#if drawn}<BookCover title={picked.title} author={picked.authors[0]} coverKey={null} src={cover} audio />{:else if cover}<img src={cover} alt="" />{:else}<BookCover title={picked.title} author={picked.authors[0]} coverKey={null} />{/if}
            </div>
            <h2>{details?.title ?? picked.title}</h2>
            <p class="by">
              {#each details?.authors ?? picked.authors as a (a)}<button class="author" title={tr('More by {author}', { author: a })} onclick={() => more(a)}>{a}</button>{/each}
            </p>

            {#if detailsError}
              <p class="error">{detailsError}</p>
              <button onclick={() => picked && pick(picked)}>{tr('Try again')}</button>
            {:else if !details}
              <div class="ghost-details" role="status" aria-label={tr('Loading')}>
                <span class="sk" style:width="60%" style:height="12px"></span>
                <span class="sk" style:width="140px" style:height="40px" style:border-radius="999px"></span>
                {#each { length: 4 } as _, i (i)}<span class="sk" style:width="{92 - i * 9}%" style:height="11px"></span>{/each}
              </div>
            {:else}
              <p class="facts">
                {[
                  details.languages.map(languageName).join(', '),
                  audio && details.parts ? trn(details.parts, '{n} chapter', '{n} chapters') : '',
                  picked.duration ? formatDuration(picked.duration * 1000) : '',
                  details.size ? formatBytes(details.size) : '',
                ]
                  .filter(Boolean)
                  .join(' · ')}
              </p>

              {#if ownedId !== null}
                <button class="primary wide" onclick={() => ownedId !== null && onopen(ownedId)}>
                  <Icon name={audio ? 'headphones' : 'reading'} size={16} />
                  {audio ? tr('Listen') : tr('Read')}
                </button>
              {:else if download?.state === 'done'}
                <p class="hint">{tr('Downloaded. It will show up in your library after the next scan.')}</p>
              {:else if download}
                <DownloadProgress item={download} />
              {:else if !details.parts}
                <p class="hint">{tr('There is no version of this one that Biblion can open.')}</p>
              {:else if !details.path}
                <p class="hint">{info.one === 'audiobook' ? tr('Choose a folder for your audiobooks first, under Library in Settings.') : tr('Choose a folder for your books first, under Library in Settings.')}</p>
                <button class="wide" onclick={() => nav.go({ name: 'settings', panel: 'library' })}>{tr('Open Settings')}</button>
              {:else}
                <button class="primary wide" onclick={() => details && free.start(source, details)}>
                  <Icon name="save" size={16} /> {tr('Add to library')}
                </button>
                <p class="where" title={details.path}>{tr('Goes to {path}', { path: details.path })}</p>
              {/if}

              {#if details.description}<p class="description">{plainText(details.description)}</p>{/if}
              {#if details.subjects.length}
                <div class="chips">{#each details.subjects as s (s)}<span>{s}</span>{/each}</div>
              {/if}
              <p class="rights">
                {tr('{rights} Its rights are checked for the United States; elsewhere, check your country’s law.', { rights: details.rights ?? tr('No copyright information.') })}
              </p>
              <button class="ghost link" onclick={() => details && openUrl(details.url)}><Icon name="globe" size={14} /> {tr('See its page')}</button>
            {/if}
          </aside>
        {/key}
      {/if}
    </div>
  {/if}
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    padding: 22px 28px 12px;
  }

  h1 {
    margin: 0;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
  }

  header p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: 13px;
  }

  .stamp {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 13px;
    background: var(--accent-soft);
    color: var(--accent);
  }

  .topics {
    display: flex;
    flex: 1 1 100%;
    flex-wrap: wrap;
    gap: 7px;
    padding-top: 2px;
  }

  .topics button {
    padding: 5px 13px;
    border-radius: 999px;
    color: var(--muted);
    font-size: 13px;
  }

  .topics button.on {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--text);
    font-weight: 600;
  }

  .author {
    margin-right: 10px;
    padding: 0;
    border: none;
    background: none;
    color: var(--muted);
    font-size: inherit;
    text-align: left;
  }

  .author:hover:not(:disabled) {
    background: none;
    color: var(--accent);
    text-decoration: underline;
  }

  .authors {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    max-width: 460px;
    margin-top: 8px;
  }

  .authors button {
    padding: 6px 14px;
    border-radius: 999px;
    font-size: 13px;
  }

  .intro {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    max-width: 440px;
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
    animation: breathe 4s ease-in-out infinite alternate;
  }

  :global(html.idle) .glow {
    animation-play-state: paused;
  }

  @keyframes breathe {
    to {
      scale: 1.12;
    }
  }

  .hint,
  .rights,
  .where,
  .facts,
  .by,
  .meta {
    color: var(--muted);
    font-size: 13px;
  }

  form {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 4px 28px 14px;
  }

  .field {
    flex: 1 1 220px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 14px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface);
    color: var(--muted);
  }

  .field:focus-within {
    border-color: var(--accent);
  }

  .field input {
    flex: 1;
    min-width: 0;
    padding: 9px 0;
    border: none;
    outline: none;
    background: none;
    color: var(--text);
  }

  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }

  .body.split {
    grid-template-columns: minmax(0, 1fr) minmax(260px, 340px);
  }

  .results {
    overflow-y: auto;
    padding: 14px 28px 28px;
  }

  .ghost-details {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-top: 8px;
  }

  .ghost-book {
    display: flex;
    flex-direction: column;
    gap: 8px;
    pointer-events: none;
  }

  .ghost-cover {
    aspect-ratio: 2 / 3;
    width: 100%;
    border-radius: 6px;
  }

  .ghost-cover.cd {
    aspect-ratio: 1;
    border-radius: 50%;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 22px 18px;
    transition: opacity 160ms;
  }

  .grid.audio {
    grid-template-columns: repeat(auto-fill, minmax(calc(134px * var(--audio-ratio)), 1fr));
  }

  .grid.dim {
    opacity: 0.5;
  }

  .book {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    padding: 0;
    border: none;
    background: none;
    text-align: left;
  }

  .book:hover {
    background: none;
  }

  .book .cover {
    display: block;
    aspect-ratio: 2 / 3;
    margin-bottom: 6px;
    border-radius: 6px;
    overflow: hidden;
    box-shadow: var(--shadow);
    transition:
      translate 220ms cubic-bezier(0.2, 0.8, 0.2, 1),
      box-shadow 220ms;
  }

  .book .cover.audio-holder {
    aspect-ratio: var(--audio-ratio);
    margin-bottom: 10px;
  }

  .book:hover .cover {
    translate: 0 -5px;
    box-shadow: 0 14px 28px rgb(0 0 0 / 0.28);
  }

  .book.on .cover {
    outline: 3px solid var(--accent);
    outline-offset: 3px;
  }

  .book strong {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    font-size: 14px;
  }

  .meta {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
  }

  .meta.good {
    color: var(--accent);
    font-weight: 600;
  }

  .more {
    display: block;
    margin: 28px auto 0;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 80px 20px;
    text-align: center;
    color: var(--muted);
  }

  aside {
    position: relative;
    overflow-y: auto;
    padding: 20px 22px 28px;
    border-left: 1px solid var(--border);
    background: var(--surface);
  }

  aside h2 {
    margin: 16px 0 2px;
    font-size: 19px;
  }

  aside p {
    margin: 0 0 12px;
  }

  aside .by {
    margin-bottom: 6px;
  }

  .close {
    position: absolute;
    top: 12px;
    right: 12px;
  }

  .big-cover {
    width: 150px;
    aspect-ratio: 2 / 3;
    margin: 8px auto 0;
    border-radius: 8px;
    overflow: hidden;
    box-shadow: 0 16px 36px rgb(0 0 0 / 0.3);
  }

  .big-cover.square {
    width: 180px;
    aspect-ratio: 1;
  }

  .big-cover.audio-holder {
    width: min(100%, 180px * var(--audio-ratio));
    aspect-ratio: auto;
    margin-top: 28px;
  }

  .big-cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .wide {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    width: 100%;
    margin-bottom: 8px;
  }

  .where {
    overflow-wrap: anywhere;
    font-size: 12px;
  }

  .description {
    margin-top: 16px;
    line-height: 1.55;
    white-space: pre-line;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 14px;
  }

  .chips span {
    padding: 3px 10px;
    border-radius: 999px;
    background: var(--surface-2);
    font-size: 12px;
  }

  .rights {
    font-size: 12px;
  }

  .link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .error {
    color: var(--danger);
  }


  @keyframes spin {
    to {
      rotate: 1turn;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .glow {
      animation: none;
    }
  }
</style>
