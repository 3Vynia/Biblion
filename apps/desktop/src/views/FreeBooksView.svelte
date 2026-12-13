<script lang="ts">
  // Finds free books (Project Gutenberg) and audiobooks (LibriVox) and adds
  // them to the library. Nothing is asked for until a source is turned on and
  // the user searches; covers are only fetched for the book being looked at.
  import { tr, trn } from '../lib/i18n.svelte'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { onMount } from 'svelte'
  import { asObject } from '../lib/uiSettings.svelte'
  import BookCover from '../components/BookCover.svelte'
  import Icon from '../components/Icon.svelte'
  import { api, errorMessage } from '../lib/api'
  import { formatBytes, formatDuration, languageName, plainText } from '../lib/format'
  import { free, SOURCES } from '../lib/free.svelte'
  import { rise } from '../lib/motion'
  import { nav } from '../lib/nav.svelte'
  import type { BookId, FreeBook, FreeDetails, FreeSource } from '../lib/types'

  interface Props {
    onopen: (id: BookId) => void
  }

  let { onopen }: Props = $props()

  const LANGUAGES = ['en', 'es', 'fr', 'de', 'it', 'pt', 'nl', 'fi', 'ru', 'zh', 'la', 'ca']

  const info = $derived(SOURCES.find((s) => s.id === free.source)!)
  const isOn = $derived(free.on.includes(free.source))

  let picked = $state<FreeBook | null>(null)
  let details = $state<FreeDetails | null>(null)
  let detailsError = $state<string | null>(null)
  let turnError = $state<string | null>(null)
  let field = $state<HTMLInputElement>()

  /** LibriVox has audiobooks, shown the way chosen in Settings. */
  const drawn = $derived(asObject(free.source === 'librivox'))
  const cover = $derived(picked && free.cover(free.source, picked.id))
  const download = $derived(picked ? free.download(free.source, picked.id) : undefined)
  const ownedId = $derived(download?.bookId ?? details?.owned ?? null)
  const fraction = $derived(download?.total ? Math.min(1, download.done / download.total) : 0)

  /** Only the books on screen (or about to be) ask for their cover. */
  function coverInSight(node: HTMLElement, id: string) {
    const source = free.source
    const observer = new IntersectionObserver(
      ([e]) => (e.isIntersecting ? free.wantCover(source, id) : free.skipCover(source, id)),
      { rootMargin: '120px' },
    )
    observer.observe(node)
    return {
      destroy() {
        observer.disconnect()
        free.skipCover(source, id)
      },
    }
  }

  async function pick(b: FreeBook) {
    const source = free.source
    const still = () => picked?.id === b.id && free.source === source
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

  function unpick() {
    picked = null
  }

  async function turnOn(source: FreeSource) {
    turnError = null
    try {
      await free.turn(source, true)
      free.show(source)
      setTimeout(() => field?.focus())
    } catch (e) {
      turnError = errorMessage(e)
    }
  }

  function search(e?: Event) {
    e?.preventDefault()
    unpick()
    free.search()
  }

  onMount(() => void free.load())
</script>

<div class="screen">
  <header in:rise={{ y: 6 }}>
    <div>
      <span class="subtitle">{tr('Discover')}</span>
      <h1>{tr('Free books')}</h1>
    </div>
    <div class="segmented" role="radiogroup" aria-label={tr('Source')}>
      {#each SOURCES as s (s.id)}
        <button role="radio" aria-checked={free.source === s.id} class:on={free.source === s.id} onclick={() => (unpick(), free.show(s.id))}>
          <Icon name={s.id === 'librivox' ? 'headphones' : 'reading'} size={14} />
          {s.name}
        </button>
      {/each}
    </div>
  </header>

  {#if !isOn}
    <div class="intro" in:rise={{ y: 10 }}>
      <div class="glow"><Icon name={info.id === 'librivox' ? 'headphones' : 'reading'} size={40} strokeWidth={1.4} /></div>
      <h2>{info.name}</h2>
      <p>{tr(info.what)}</p>
      <p class="hint">{tr(info.sends)} {tr('No account, and nothing about you or your library. You can turn it off in Settings.')}</p>
      <button class="primary" onclick={() => turnOn(info.id)}>{tr('Turn on {name}', { name: info.name })}</button>
      {#if turnError}<p class="error">{turnError}</p>{/if}
    </div>
  {:else}
    <form onsubmit={search} in:rise={{ y: 6, delay: 40 }}>
      <label class="field">
        <Icon name="search" size={16} />
        <input bind:this={field} bind:value={free.text} placeholder={tr('Title or author')} aria-label={tr('Title or author')} spellcheck="false" />
      </label>
      <select bind:value={free.language} aria-label={tr('Language')} onchange={() => free.shown && search()}>
        <option value="">{tr('Any language')}</option>
        {#each LANGUAGES as l (l)}<option value={l}>{languageName(l)}</option>{/each}
      </select>
      <button class="primary" type="submit" disabled={free.searching}>{free.text.trim() ? tr('Search') : tr('Most popular')}</button>
    </form>

    <div class="body" class:split={picked}>
      <div class="results">
        {#if free.error}
          <div class="empty">
            <Icon name="globe" size={30} />
            <p>{free.error}</p>
            <button onclick={() => search()}>{tr('Try again')}</button>
          </div>
        {:else if free.searching && !free.items.length}
          <div class="empty"><span class="spinner" aria-label={tr('Searching')}></span></div>
        {:else if !free.shown}
          <div class="empty">
            <Icon name="sparkle" size={34} strokeWidth={1.3} />
            <p>{tr('Search for a title or an author, or leave it empty to see the most popular.')}</p>
          </div>
        {:else if !free.items.length}
          <div class="empty">
            <Icon name="search" size={30} />
            <p>{tr('Nothing found. Try fewer words, or any language.')}</p>
          </div>
        {:else}
          <div class="grid" class:audio={drawn} class:dim={free.searching}>
            {#each free.items as b, i (b.id)}
              {@const d = free.download(free.source, b.id)}
              <button class="book" class:on={picked?.id === b.id} onclick={() => pick(b)} in:rise={{ y: 12, delay: (i % 25) * 22 }}>
                <span class="cover" class:audio-holder={drawn} use:coverInSight={b.id}><BookCover title={b.title} author={b.authors[0]} coverKey={null} src={free.cover(free.source, b.id)} audio={drawn} /></span>
                <strong>{b.title}</strong>
                <span class="by">{b.authors.slice(0, 2).join(', ')}</span>
                {#if d?.state === 'done'}
                  <span class="meta good"><Icon name="check" size={12} /> {tr('In your library')}</span>
                {:else if d && d.state !== 'failed'}
                  <span class="meta">{tr('Downloading…')}</span>
                {:else if b.duration}
                  <span class="meta">{formatDuration(b.duration * 1000)}</span>
                {/if}
              </button>
            {/each}
          </div>
          {#if free.more}
            <button class="more" disabled={free.searching} onclick={() => free.search(true)}>{free.searching ? tr('Loading…') : tr('Show more')}</button>
          {/if}
        {/if}
      </div>

      {#if picked}
        {#key picked.id}
          <aside aria-label={tr('About this book')} in:rise={{ y: 14 }}>
            <button class="ghost close" onclick={unpick} aria-label={tr('Close')}><Icon name="close" size={16} /></button>
            <div class="big-cover" class:square={free.source === 'librivox' && !drawn && cover} class:audio-holder={drawn}>
              {#if drawn}<BookCover title={picked.title} author={picked.authors[0]} coverKey={null} src={cover} audio />{:else if cover}<img src={cover} alt="" />{:else}<BookCover title={picked.title} author={picked.authors[0]} coverKey={null} />{/if}
            </div>
            <h2>{details?.title ?? picked.title}</h2>
            <p class="by">{(details?.authors ?? picked.authors).join(', ')}</p>

            {#if detailsError}
              <p class="error">{detailsError}</p>
              <button onclick={() => picked && pick(picked)}>{tr('Try again')}</button>
            {:else if !details}
              <span class="spinner" aria-label={tr('Loading')}></span>
            {:else}
              <p class="facts">
                {[
                  details.languages.map(languageName).join(', '),
                  free.source === 'librivox' && details.parts ? trn(details.parts, '{n} chapter', '{n} chapters') : '',
                  picked.duration ? formatDuration(picked.duration * 1000) : '',
                  details.size ? formatBytes(details.size) : '',
                ]
                  .filter(Boolean)
                  .join(' · ')}
              </p>

              {#if ownedId !== null}
                <button class="primary wide" onclick={() => ownedId !== null && onopen(ownedId)}>
                  <Icon name={free.source === 'librivox' ? 'headphones' : 'reading'} size={16} />
                  {free.source === 'librivox' ? tr('Listen') : tr('Read')}
                </button>
              {:else if download?.state === 'done'}
                <p class="hint">{tr('Downloaded. It will show up in your library after the next scan.')}</p>
              {:else if download && download.state !== 'failed'}
                <div class="progress" role="progressbar" aria-label={tr('Download')} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(fraction * 100)}>
                  <span style:width="{fraction * 100}%"></span>
                </div>
                <div class="progress-row">
                  <span>{download.total ? tr('{done} of {total}', { done: formatBytes(download.done), total: formatBytes(download.total) }) : formatBytes(download.done)}</span>
                  <button class="ghost" disabled={download.state === 'stopping'} onclick={() => picked && free.stop(free.source, picked.id)}>
                    {download.state === 'stopping' ? tr('Stopping…') : tr('Cancel')}
                  </button>
                </div>
              {:else if !details.parts}
                <p class="hint">{tr('There is no version of this one that Biblion can open.')}</p>
              {:else if !details.path}
                <p class="hint">{info.one === 'audiobook' ? tr('Choose a folder for your audiobooks first, under Library in Settings.') : tr('Choose a folder for your books first, under Library in Settings.')}</p>
                <button class="wide" onclick={() => nav.go({ name: 'settings', panel: 'library' })}>{tr('Open Settings')}</button>
              {:else}
                {#if download?.error}<p class="error">{download.error}</p>{/if}
                <button class="primary wide" onclick={() => details && free.start(free.source, details)}>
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
    align-items: end;
    justify-content: space-between;
    gap: 14px;
    padding: 22px 28px 12px;
  }

  .subtitle {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--accent);
  }

  h1 {
    margin: 2px 0 0;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
  }

  .segmented {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 999px;
    background: var(--surface-2);
  }

  .segmented button {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 14px;
    border: none;
    border-radius: 999px;
    background: none;
    font-size: 13px;
    color: var(--muted);
  }

  .segmented button.on {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
    box-shadow: var(--shadow);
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

  .progress {
    height: 8px;
    border-radius: 999px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .progress span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 200ms linear;
  }

  .progress-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 4px 0 12px;
    font-size: 12px;
    color: var(--muted);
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

  .spinner {
    display: block;
    width: 22px;
    height: 22px;
    margin: 12px auto;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 800ms linear infinite;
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
