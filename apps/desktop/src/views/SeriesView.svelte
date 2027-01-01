<script lang="ts">
  import { tr, trn } from '../lib/i18n.svelte'
  import { untrack } from 'svelte'
  import Icon from '../components/Icon.svelte'
  import VirtualList from '../components/VirtualList.svelte'
  import ViewSearch from '../components/ViewSearch.svelte'
  import { api } from '../lib/api'
  import { formatCount, placeholderHue } from '../lib/format'
  import { library } from '../lib/library.svelte'
  import { rise } from '../lib/motion'
  import { nav, seriesRoute } from '../lib/nav.svelte'
  import { PageCache, type Fetcher } from '../lib/pageCache'

  type Entry = [string, number]

  let filter = $state('')
  let version = $state(0)
  let list = $state<VirtualList<Entry>>()

  const fetcher = (text: string): Fetcher<Entry> => (offset, limit) => api.listSeries(text.trim() || null, offset, limit)
  const cache = new PageCache<Entry>(fetcher(''), () => untrack(() => version++), 100)
  const total = $derived.by(() => (void version, cache.total))

  let first = true
  $effect(() => {
    const f = fetcher(filter)
    if (first) {
      first = false
      return
    }
    const t = setTimeout(() => {
      untrack(() => {
        cache.reset(f)
        list?.scrollToTop()
      })
    }, 150)
    return () => clearTimeout(t)
  })

  let lastRevision = untrack(() => library.revision)
  $effect(() => {
    if (library.revision !== lastRevision) {
      lastRevision = library.revision
      cache.refresh()
    }
  })
</script>

<div class="screen">
  <header in:rise={{ y: 6 }}>
    <div class="titles">
      <h1>{tr('Series')}</h1>
    </div>
    <span class="count">{total !== null ? trn(total, '{n} series||one', '{n} series') : ''}</span>
    <ViewSearch bind:value={filter} label={tr('Search series')} />
  </header>

  <div class="content">
    {#if total === 0}
      <p class="empty">{filter.trim() ? tr('No series match “{text}”.', { text: filter.trim() }) : tr('No series yet. Books with series information (EPUB, comics) appear here.')}</p>
    {:else}
      <VirtualList bind:this={list} {cache} {version} rowHeight={64}>
        {#snippet placeholder(i: number)}
          <div class="entry ghost-row" aria-hidden="true"><span class="sk ghost-icon"></span><span class="sk ghost-name" style:width="{30 + ((i * 37) % 35)}%"></span></div>
        {/snippet}
        {#snippet row([name, count]: Entry)}
          <button class="entry" onclick={() => nav.go(seriesRoute(name))}>
            <span class="stack" style:--hue={placeholderHue(name)} aria-hidden="true">
              <span></span><span></span><span></span>
            </span>
            <span class="name">{name}</span>
            <span class="books">{trn(count, '{n} book', '{n} books')}</span>
            <Icon name="chevronRight" size={16} />
          </button>
        {/snippet}
      </VirtualList>
    {/if}
  </div>
</div>

<style>
  .ghost-row {
    pointer-events: none;
  }

  .ghost-icon {
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
  }

  .ghost-name {
    height: 12px;
    border-radius: 6px;
  }

  .screen {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 22px 28px 10px;
  }

  h1 {
    margin: 0;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
  }

  .count {
    flex: 1;
    color: var(--muted);
    padding-top: 14px;
  }

  .content {
    flex: 1;
    min-height: 0;
    padding: 0 20px;
  }

  .entry {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    height: 56px;
    padding: 0 12px;
    border: none;
    border-radius: 10px;
    background: transparent;
    text-align: left;
    color: var(--muted);
  }

  .entry:hover:not(:disabled) {
    background: var(--surface);
    color: var(--text);
  }

  /* Three fanned "books" standing for the series. */
  .stack {
    position: relative;
    width: 38px;
    height: 40px;
    flex-shrink: 0;
  }

  .stack span {
    position: absolute;
    bottom: 0;
    width: 22px;
    height: 34px;
    border-radius: 2px 4px 4px 2px;
    background: linear-gradient(160deg, hsl(var(--hue) 40% 48%), hsl(var(--hue) 45% 28%));
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.3);
    transition: transform 260ms var(--ease);
  }

  .stack span:nth-child(1) {
    left: 0;
    filter: brightness(0.75);
  }

  .stack span:nth-child(2) {
    left: 7px;
    filter: brightness(0.88);
  }

  .stack span:nth-child(3) {
    left: 14px;
  }

  .entry:hover .stack span:nth-child(1) {
    transform: rotate(-10deg) translateX(-3px);
  }

  .entry:hover .stack span:nth-child(3) {
    transform: rotate(8deg) translateX(3px);
  }

  .name {
    flex: 1;
    min-width: 0;
    color: var(--text);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .books {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .empty {
    color: var(--muted);
    text-align: center;
    margin-top: 60px;
  }
</style>
