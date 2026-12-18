<script lang="ts">
  // One source on its own: what is popular or new there, its search, and
  // the filters its extension offers (genres, kinds, order, status…).
  import { languageName } from '../lib/format'
  import { tr } from '../lib/i18n.svelte'
  import { manga } from '../lib/manga.svelte'
  import { countChanges, defaults, type FilterValue } from '../lib/mangaFilters'
  import { rise } from '../lib/motion'
  import Icon from './Icon.svelte'
  import MangaFilters from './MangaFilters.svelte'

  let { inSight }: { inSight: (node: HTMLElement, path: string | null) => { update(p: string | null): void; destroy(): void } } = $props()

  const b = $derived(manga.browsing!)
  let text = $state('')
  let panel = $state(false)
  let draft = $state<FilterValue[]>([])
  let end = $state<HTMLElement>()

  const set = $derived(b.filters ? countChanges(b.filters, b.values) : 0)

  function search(e: SubmitEvent) {
    e.preventDefault()
    manga.show(text.trim() || set ? 'SEARCH' : 'POPULAR', text.trim())
  }

  function openPanel() {
    draft = JSON.parse(JSON.stringify(b.values)) as FilterValue[]
    panel = true
  }

  function apply() {
    panel = false
    manga.show('SEARCH', text.trim(), draft)
  }

  function reset() {
    if (b.filters) draft = defaults(b.filters)
  }

  // More comes as the end of the list comes into view.
  $effect(() => {
    if (!end) return
    const observer = new IntersectionObserver(([e]) => e.isIntersecting && manga.page(), { rootMargin: '600px' })
    observer.observe(end)
    return () => observer.disconnect()
  })
</script>

<div class="source" in:rise={{ y: 8 }}>
  <div class="top">
    <button class="back ghost" onclick={() => manga.stopBrowsing()}><Icon name="chevron-left" size={16} /> {tr('Back')}</button>
    <span class="mark" use:inSight={b.source.iconUrl}>
      {#if manga.covers[b.source.iconUrl]}<img src={manga.covers[b.source.iconUrl]} alt="" />{:else}{b.source.name.slice(0, 1)}{/if}
    </span>
    <h2>{b.source.name}</h2>
    <small>{b.source.lang === 'all' ? tr('Several languages') : languageName(b.source.lang)}</small>
  </div>

  <div class="bar">
    <div class="segmented" role="radiogroup" aria-label={tr('Show')}>
      <button role="radio" aria-checked={b.mode === 'POPULAR'} class:on={b.mode === 'POPULAR'} onclick={() => ((text = ''), manga.show('POPULAR'))}>{tr('Popular')}</button>
      {#if b.source.supportsLatest}
        <button role="radio" aria-checked={b.mode === 'LATEST'} class:on={b.mode === 'LATEST'} onclick={() => ((text = ''), manga.show('LATEST'))}>{tr('Latest')}</button>
      {/if}
    </div>
    <form onsubmit={search}>
      <label class="field">
        <Icon name="search" size={15} />
        <input bind:value={text} data-view-search placeholder={tr('Search in {name}', { name: b.source.name })} aria-label={tr('Search in {name}', { name: b.source.name })} spellcheck="false" />
      </label>
    </form>
    <button class="filter-button" class:on={set > 0} onclick={openPanel} disabled={!b.filters?.length} aria-expanded={panel}>
      <Icon name="sliders" size={15} />
      {tr('Filters')}
      {#if set}<span class="count">{set}</span>{/if}
    </button>
  </div>

  {#if b.error && !b.items.length}
    <p class="trouble" role="alert"><Icon name="info" size={15} /> {b.error}</p>
  {/if}

  <div class="grid">
    {#each b.items as m (m.id)}
      <button class="manga" title={m.title} onclick={() => manga.open(m)}>
        <span class="cover" use:inSight={m.thumbnailUrl}>
          {#if m.thumbnailUrl && manga.covers[m.thumbnailUrl]}
            <img src={manga.covers[m.thumbnailUrl]} alt="" draggable="false" />
          {:else}
            <span class="fallback">{m.title}</span>
          {/if}
        </span>
        <span class="name">{m.title}</span>
      </button>
    {/each}
    {#if b.loading}
      {#each { length: b.items.length ? 6 : 18 } as _}
        <div class="manga ghost" aria-hidden="true"><span class="cover"></span></div>
      {/each}
    {/if}
  </div>
  {#if !b.loading && !b.items.length && !b.error}
    <p class="hint none">{tr('Nothing found here.')}</p>
  {/if}
  {#if b.error && b.items.length}
    <p class="trouble"><Icon name="info" size={15} /> {b.error} <button class="ghost" onclick={() => manga.page()}>{tr('Try again')}</button></p>
  {/if}
  <div bind:this={end} class="end"></div>
</div>

{#if panel && b.filters}
  <div class="backdrop" role="presentation" onclick={() => (panel = false)}></div>
  <aside class="panel" aria-label={tr('Filters')} in:rise={{ y: 0, duration: 220 }}>
    <header>
      <h3>{tr('Filters')}</h3>
      <button class="ghost" onclick={() => (panel = false)} aria-label={tr('Close')}><Icon name="close" size={16} /></button>
    </header>
    <div class="body">
      <MangaFilters filters={b.filters} bind:values={draft} />
    </div>
    <footer>
      <button class="ghost" onclick={reset}>{tr('Reset')}</button>
      <button class="primary" onclick={apply}>{tr('Apply')}</button>
    </footer>
  </aside>
{/if}

<style>
  .source {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 0 28px 40px;
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: -8px;
  }

  .top h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 24px;
  }

  .top small {
    color: var(--muted);
  }

  .mark {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    overflow: hidden;
    border-radius: 9px;
    background: var(--surface-2);
    color: var(--accent);
    font-weight: 700;
  }

  .mark img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .bar form {
    flex: 1 1 240px;
  }

  .segmented {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 999px;
    background: var(--surface-2);
  }

  .segmented button {
    padding: 6px 14px;
    border: none;
    border-radius: 999px;
    background: none;
    color: var(--muted);
    font-size: 13px;
  }

  .segmented button.on {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
    box-shadow: var(--shadow);
  }

  .field {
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

  .filter-button {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }

  .filter-button.on {
    border-color: var(--accent);
    color: var(--accent);
  }

  .count {
    min-width: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-text);
    font-size: 11px;
    line-height: 18px;
    text-align: center;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 18px 14px;
  }

  .manga {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }

  .cover {
    position: relative;
    display: block;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: 10px;
    background: var(--surface-2);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--text) 10%, transparent),
      0 8px 18px -12px rgb(0 0 0 / 0.5);
    transition:
      transform 0.35s var(--calm, ease),
      box-shadow 0.35s var(--calm, ease);
  }

  .manga:not(.ghost):hover .cover,
  .manga:focus-visible .cover {
    transform: translateY(-3px);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--accent) 50%, transparent),
      0 14px 24px -14px rgb(0 0 0 / 0.6);
  }

  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .fallback {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 10px;
    background: radial-gradient(circle, color-mix(in srgb, var(--accent) 22%, transparent) 1px, transparent 1.4px) 0 0 / 6px 6px;
    color: var(--muted);
    font-family: var(--serif);
    font-size: 13px;
    text-align: center;
  }

  .name {
    display: -webkit-box;
    overflow: hidden;
    font-size: 13px;
    font-weight: 600;
    line-height: 1.3;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .ghost .cover {
    background: linear-gradient(90deg, var(--surface-2), var(--surface), var(--surface-2)) 0 0 / 300% 100%;
    animation: shimmer 1.6s linear infinite;
  }

  @keyframes shimmer {
    to {
      background-position: -300% 0;
    }
  }

  .end {
    height: 1px;
  }

  .none {
    text-align: center;
  }

  .trouble {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    padding: 10px 14px;
    border: 1px solid var(--border);
    border-radius: 12px;
    color: var(--muted);
  }

  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgb(0 0 0 / 0.3);
  }

  .panel {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 61;
    display: flex;
    flex-direction: column;
    width: min(380px, 92vw);
    border-left: 1px solid var(--border);
    background: var(--bg);
    box-shadow: -20px 0 40px -20px rgb(0 0 0 / 0.5);
  }

  .panel header,
  .panel footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 14px 18px;
  }

  .panel header {
    border-bottom: 1px solid var(--border);
  }

  .panel h3 {
    margin: 0;
    font-family: var(--serif);
    font-size: 19px;
  }

  .panel .body {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    align-content: flex-start;
    gap: 10px;
    overflow-y: auto;
    padding: 16px 18px;
  }

  .panel footer {
    border-top: 1px solid var(--border);
  }

  @container manga (max-width: 640px) {
    .source {
      padding-inline: 16px;
    }

    .grid {
      grid-template-columns: repeat(auto-fill, minmax(110px, 1fr));
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .ghost .cover {
      animation: none;
    }
  }
</style>
