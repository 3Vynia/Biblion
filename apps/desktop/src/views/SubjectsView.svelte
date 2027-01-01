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
  import { nav, tagRoute } from '../lib/nav.svelte'
  import { PageCache, type Fetcher } from '../lib/pageCache'
  import type { TagEntry } from '../lib/types'

  let filter = $state('')
  let version = $state(0)
  let list = $state<VirtualList<TagEntry>>()

  const fetcher = (prefix: string): Fetcher<TagEntry> => (offset, limit) => api.listTags(prefix.trim() || null, offset, limit)
  const cache = new PageCache<TagEntry>(fetcher(''), () => untrack(() => version++), 100)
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
    <div>
      <h1>{tr('Subjects')}</h1>
    </div>
    <span class="count">{total !== null ? trn(total, '{n} subject', '{n} subjects') : ''}</span>
    <ViewSearch bind:value={filter} label={tr('Search subjects')} />
  </header>

  <div class="content">
    {#if total === 0}
      <p class="empty">
        {filter.trim() ? tr('No subjects match “{text}”.', { text: filter.trim() }) : tr('No subjects yet. They come from the books’ own metadata (EPUB subjects, comic genres).')}
      </p>
    {:else}
      <VirtualList bind:this={list} {cache} {version} rowHeight={56}>
        {#snippet placeholder(i: number)}
          <div class="entry ghost-row" aria-hidden="true"><span class="sk ghost-icon"></span><span class="sk ghost-name" style:width="{30 + ((i * 37) % 35)}%"></span></div>
        {/snippet}
        {#snippet row(t: TagEntry)}
          <button class="entry" onclick={() => nav.go(tagRoute(t.name))}>
            <span class="dot" style:--hue={placeholderHue(t.name)}><Icon name="tag" size={15} /></span>
            <span class="name">{t.name}</span>
            <span class="books">{trn(t.book_count, '{n} book', '{n} books')}</span>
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
    height: 48px;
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

  .dot {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    border-radius: 10px;
    color: hsl(var(--hue) 55% 45%);
    background: hsl(var(--hue) 50% 50% / 0.14);
    transition: transform 220ms var(--ease);
  }

  .entry:hover .dot {
    transform: rotate(-10deg) scale(1.08);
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
