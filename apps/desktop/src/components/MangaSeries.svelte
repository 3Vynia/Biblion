<script lang="ts">
  // One series: its cover and story, and its chapters to keep. Nothing is
  // read online: chapters are downloaded into the manga folder and read
  // from the library like any comic.
  import { downloads } from '../lib/downloads.svelte'
  import { tr, trn } from '../lib/i18n.svelte'
  import { chapterLabel, manga } from '../lib/manga.svelte'
  import { rise } from '../lib/motion'
  import type { BookId, MangaChapter } from '../lib/types'
  import DownloadProgress from './DownloadProgress.svelte'
  import Icon from './Icon.svelte'

  let { onopen }: { onopen: (id: BookId) => void } = $props()

  const opened = $derived(manga.opened!)
  const details = $derived(opened.details)
  const cover = $derived(opened.found.thumbnailUrl ? manga.covers[opened.found.thumbnailUrl] : null)
  let newestFirst = $state(false)
  let picked = $state<Set<number>>(new Set())
  let last = $state<number | null>(null)
  let more = $state(false)

  $effect(() => {
    if (opened.found.thumbnailUrl) manga.wantCover(opened.found.thumbnailUrl)
  })

  /** Kept before, or just now. */
  function bookOf(c: MangaChapter): BookId | null | undefined {
    const id = String(c.id)
    const d = downloads.items.find((x) => x.kind === 'manga' && x.id === id)
    if (d?.state === 'done') return d.book ?? opened.saved[id] ?? null
    return id in opened.saved ? opened.saved[id] : undefined
  }
  const itemOf = (c: MangaChapter) => downloads.items.find((x) => x.kind === 'manga' && x.id === String(c.id) && x.state !== 'done')

  const chapters = $derived(opened.chapters ? (newestFirst ? [...opened.chapters].reverse() : opened.chapters) : [])
  const missing = $derived((opened.chapters ?? []).filter((c) => bookOf(c) === undefined && !itemOf(c)))
  const kept = $derived((opened.chapters ?? []).filter((c) => bookOf(c) !== undefined).length)
  const pickedList = $derived((opened.chapters ?? []).filter((c) => picked.has(c.id)))

  // Shift+click picks every chapter between, as in a file manager.
  function pick(c: MangaChapter, e: MouseEvent) {
    const next = new Set(picked)
    if (e.shiftKey && last !== null) {
      const ids = chapters.map((x) => x.id)
      const [a, b] = [ids.indexOf(last), ids.indexOf(c.id)].sort((x, y) => x - y)
      for (const id of ids.slice(a, b + 1)) next.add(id)
    } else if (next.has(c.id)) next.delete(c.id)
    else next.add(c.id)
    last = c.id
    picked = next
  }

  async function take(list: MangaChapter[]) {
    picked = new Set()
    await manga.download(list.filter((c) => bookOf(c) === undefined && !itemOf(c)))
  }

  const date = (ms: string) => {
    const n = Number(ms)
    return n > 0 ? new Date(n).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' }) : ''
  }
</script>

<div class="series" in:rise={{ y: 8 }}>
  <button class="back ghost" onclick={() => manga.close()}><Icon name="chevron-left" size={16} /> {tr('Back')}</button>

  <section class="hero">
    <div class="cover">
      {#if cover}<img src={cover} alt="" />{:else}<span>{opened.found.title}</span>{/if}
    </div>
    <div class="about">
      <h2>{details?.title ?? opened.found.title}</h2>
      {#if details}
        <p class="who">
          {[details.author, details.artist && details.artist !== details.author ? details.artist : null].filter(Boolean).join(' · ')}
          {#if details.source}<span class="from">{details.source.displayName}</span>{/if}
        </p>
        {#if details.genre.length}
          <ul class="genres">
            {#each details.genre.slice(0, 10) as g}<li>{g}</li>{/each}
          </ul>
        {/if}
        {#if details.description}
          <p class="story" class:more>{details.description}</p>
          {#if details.description.length > 280}
            <button class="link" onclick={() => (more = !more)}>{more ? tr('Show less') : tr('Show more')}</button>
          {/if}
        {/if}
      {:else if !opened.error}
        <span class="line"></span><span class="line short"></span>
      {/if}
    </div>
  </section>

  {#if opened.error}
    <p class="trouble" role="alert"><Icon name="info" size={15} /> {opened.error}</p>
  {:else if !opened.chapters}
    <div class="ghost-chapters" role="status" aria-label={tr('Asking for its chapters…')}>
      {#each { length: 8 } as _, i (i)}<div class="ghost-chapter"><span class="sk" style:width="{35 + ((i * 29) % 30)}%" style:height="13px" style:animation-delay="{i * 60}ms"></span><span class="sk" style:width="70px" style:height="11px"></span></div>{/each}
    </div>
  {:else}
    <section class="chapters" aria-label={tr('Chapters')}>
      <header>
        <div>
          <h3>{trn(opened.chapters.length, '{n} chapter', '{n} chapters')}</h3>
          <small>{kept ? tr('{n} in your library', { n: kept }) : tr('Downloaded chapters are read in the library, like any comic.')}</small>
        </div>
        <div class="acts">
          <button class="ghost" onclick={() => (newestFirst = !newestFirst)} title={tr('Order')}>
            <Icon name="filter" size={14} />
            {newestFirst ? tr('Newest first') : tr('First to last')}
          </button>
          {#if pickedList.length}
            <button class="ghost" onclick={() => (picked = new Set())}>{tr('Clear')}</button>
            <button class="primary" onclick={() => take(pickedList)}><Icon name="save" size={14} /> {trn(pickedList.length, 'Download {n} chapter', 'Download {n} chapters')}</button>
          {:else if missing.length}
            <button class="primary" onclick={() => take(missing)}><Icon name="save" size={14} /> {missing.length === opened.chapters.length ? tr('Download all') : trn(missing.length, 'Download the {n} missing', 'Download the {n} missing')}</button>
          {/if}
        </div>
      </header>
      <p class="tip hint">{tr('Tick chapters to download only those; Shift+click ticks a whole run.')}</p>
      <ol>
        {#each chapters as c (c.id)}
          {@const book = bookOf(c)}
          {@const item = itemOf(c)}
          <li class:kept={book !== undefined} class:picked={picked.has(c.id)}>
            {#if book === undefined && !item}
              <input type="checkbox" checked={picked.has(c.id)} onclick={(e) => pick(c, e)} aria-label={tr('Pick “{name}”', { name: chapterLabel(c) })} />
            {:else}
              <span class="tick">{#if book !== undefined}<Icon name="check" size={14} />{/if}</span>
            {/if}
            <span class="what">
              <strong>{chapterLabel(c)}</strong>
              <small>{[c.scanlator, date(c.uploadDate)].filter(Boolean).join(' · ')}</small>
            </span>
            {#if item}
              <div class="progress"><DownloadProgress {item} /></div>
            {:else if book !== undefined}
              <button onclick={() => book !== null && onopen(book)} disabled={book === null}><Icon name="reading" size={14} /> {tr('Read')}</button>
            {:else}
              <button class="ghost" onclick={() => take([c])} aria-label={tr('Download “{name}”', { name: chapterLabel(c) })}><Icon name="save" size={14} /></button>
            {/if}
          </li>
        {:else}
          <li class="hint none">{tr('This source lists no chapters for it.')}</li>
        {/each}
      </ol>
    </section>
  {/if}
</div>

<style>
  .ghost-chapters {
    display: flex;
    flex-direction: column;
    gap: 6px;
    pointer-events: none;
  }

  .ghost-chapter {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    height: 48px;
    padding: 0 14px;
    border-radius: 10px;
    background: var(--surface);
  }

  .series {
    display: flex;
    flex-direction: column;
    gap: 18px;
    max-width: 960px;
    padding: 0 28px 40px;
  }

  .back {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: -8px;
  }

  .hero {
    display: grid;
    grid-template-columns: 180px minmax(0, 1fr);
    gap: 24px;
    align-items: start;
  }

  .cover {
    display: grid;
    place-items: center;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: 14px;
    background: radial-gradient(circle, color-mix(in srgb, var(--accent) 22%, transparent) 1px, transparent 1.4px) 0 0 / 6px 6px, var(--surface-2);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--text) 10%, transparent),
      0 22px 40px -22px rgb(0 0 0 / 0.7);
    color: var(--muted);
    font-family: var(--serif);
    text-align: center;
  }

  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .about {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .about h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 30px;
    line-height: 1.15;
  }

  .who {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--muted);
  }

  .from {
    padding: 2px 9px;
    border-radius: 999px;
    background: var(--surface-2);
    font-size: 12px;
  }

  .genres {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 2px 0;
    padding: 0;
    list-style: none;
  }

  .genres li {
    padding: 3px 10px;
    border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--border));
    border-radius: 999px;
    color: var(--accent);
    font-size: 12px;
  }

  .story {
    display: -webkit-box;
    margin: 0;
    overflow: hidden;
    max-width: 68ch;
    color: var(--muted);
    line-height: 1.6;
    white-space: pre-line;
    -webkit-line-clamp: 5;
    line-clamp: 5;
    -webkit-box-orient: vertical;
  }

  .story.more {
    display: block;
  }

  .link {
    align-self: flex-start;
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font-size: 13px;
  }

  .line {
    height: 14px;
    width: 70%;
    border-radius: 7px;
    background: var(--surface-2);
  }

  .line.short {
    width: 40%;
  }

  .chapters header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 12px;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border);
  }

  .chapters h3 {
    margin: 0;
    font-family: var(--serif);
    font-size: 20px;
  }

  .chapters header small {
    color: var(--muted);
  }

  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .acts button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .tip {
    margin: 8px 0 4px;
    color: var(--muted);
    font-size: 12px;
  }

  ol {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  ol > li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    padding: 6px 10px;
    border-radius: 12px;
    transition: background 0.2s var(--calm, ease);
  }

  ol > li:hover,
  ol > li.picked {
    background: color-mix(in srgb, var(--accent) 7%, transparent);
  }

  ol > li input {
    width: 16px;
    height: 16px;
    accent-color: var(--accent);
  }

  .tick {
    display: grid;
    place-items: center;
    width: 16px;
    color: var(--accent);
  }

  .what {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .what strong {
    overflow: hidden;
    font-weight: 600;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  li.kept .what strong {
    color: var(--muted);
  }

  .what small {
    color: var(--muted);
    font-size: 12px;
  }

  ol > li button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }

  .progress {
    flex: 0 1 300px;
  }

  .none {
    justify-content: center;
  }



  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .trouble {
    display: flex;
    gap: 8px;
    margin: 0;
    padding: 10px 14px;
    border: 1px solid var(--border);
    border-radius: 12px;
    color: var(--muted);
  }

  @container manga (max-width: 640px) {
    .series {
      padding-inline: 16px;
    }

    .hero {
      grid-template-columns: 110px minmax(0, 1fr);
      gap: 14px;
    }

    .about h2 {
      font-size: 22px;
    }

    .progress {
      flex-basis: 160px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
  }
</style>
