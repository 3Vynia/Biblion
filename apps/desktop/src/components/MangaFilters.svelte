<script lang="ts">
  // A source's own filters, drawn from what its extension describes:
  // lists, text, switches, include/exclude chips for genres, and an order.
  import { tr } from '../lib/i18n.svelte'
  import { countChanges, type FilterValue } from '../lib/mangaFilters'
  import type { MangaFilter, TriState } from '../lib/types'
  import Icon from './Icon.svelte'
  import Select from './Select.svelte'
  import Self from './MangaFilters.svelte'

  let { filters, values = $bindable() }: { filters: MangaFilter[]; values: FilterValue[] } = $props()

  const NEXT: Record<TriState, TriState> = { IGNORE: 'INCLUDE', INCLUDE: 'EXCLUDE', EXCLUDE: 'IGNORE' }
  const set = (i: number, v: FilterValue) => (values = values.map((x, j) => (j === i ? v : x)))
  const triLabel = (name: string, v: TriState) =>
    v === 'INCLUDE' ? tr('{name}: only these', { name }) : v === 'EXCLUDE' ? tr('{name}: leave out', { name }) : name
</script>

<div class="filters">
  {#each filters as f, i}
    {#if f.kind === 'header'}
      {#if f.name}<p class="header">{f.name}</p>{/if}
    {:else if f.kind === 'separator'}
      <hr />
    {:else if f.kind === 'select'}
      <div class="field">
        <span class="name">{f.name}</span>
        <Select label={f.name} value={values[i] as number} options={f.values.map((v, n) => ({ value: n, label: v }))} onchange={(v) => set(i, v)} />
      </div>
    {:else if f.kind === 'text'}
      <label class="field">
        <span class="name">{f.name}</span>
        <input class="text" value={values[i] as string} oninput={(e) => set(i, e.currentTarget.value)} spellcheck="false" />
      </label>
    {:else if f.kind === 'check'}
      <label class="check">
        <input type="checkbox" checked={values[i] as boolean} onchange={(e) => set(i, e.currentTarget.checked)} />
        {f.name}
      </label>
    {:else if f.kind === 'tri'}
      {@const v = values[i] as TriState}
      <button class="chip {v.toLowerCase()}" onclick={() => set(i, NEXT[v])} aria-label={triLabel(f.name, v)}>
        {#if v === 'INCLUDE'}<Icon name="check" size={12} />{:else if v === 'EXCLUDE'}<Icon name="close" size={12} />{/if}
        {f.name}
      </button>
    {:else if f.kind === 'sort'}
      {@const v = (values[i] as { index: number; ascending: boolean } | null) ?? { index: 0, ascending: false }}
      <div class="field">
        <span class="name">{f.name}</span>
        <div class="sort">
          <Select label={f.name} value={v.index} options={f.values.map((label, n) => ({ value: n, label }))} onchange={(n) => set(i, { ...v, index: n })} />
          <button class="ghost" onclick={() => set(i, { ...v, ascending: !v.ascending })} title={v.ascending ? tr('Ascending') : tr('Descending')} aria-label={v.ascending ? tr('Ascending') : tr('Descending')}>
            <span class="arrow" class:up={v.ascending}><Icon name="chevron-right" size={15} /></span>
          </button>
        </div>
      </div>
    {:else if f.kind === 'group'}
      {@const inner = values[i] as FilterValue[]}
      {@const set_count = countChanges(f.filters, inner)}
      <details class="group" open={f.filters.length <= 40}>
        <summary>{f.name}{#if set_count}<span class="count">{set_count}</span>{/if}</summary>
        {#if f.filters.every((x) => x.kind === 'tri' || x.kind === 'check')}
          <p class="hint">{tr('Click once to ask for it, twice to leave it out.')}</p>
        {/if}
        <div class="chips">
          <Self filters={f.filters} bind:values={() => inner, (v) => set(i, v)} />
        </div>
      </details>
    {/if}
  {/each}
</div>

<style>
  .filters {
    display: contents;
  }

  .header {
    flex-basis: 100%;
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  hr {
    flex-basis: 100%;
    margin: 4px 0;
    border: none;
    border-top: 1px solid var(--border);
  }

  .field {
    display: flex;
    flex-basis: 100%;
    flex-direction: column;
    gap: 5px;
  }

  .name {
    font-size: 12px;
    font-weight: 600;
  }

  .text {
    padding: 8px 12px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    color: var(--text);
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
  }

  .check input {
    accent-color: var(--accent);
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 5px 11px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface);
    color: var(--muted);
    font-size: 12.5px;
    transition:
      background 0.2s var(--calm, ease),
      color 0.2s var(--calm, ease),
      border-color 0.2s var(--calm, ease);
  }

  .chip.include {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--text);
  }

  .chip.exclude {
    border-color: color-mix(in srgb, var(--danger) 60%, var(--border));
    color: var(--danger);
    text-decoration: line-through;
  }

  .sort {
    display: flex;
    gap: 6px;
  }

  .arrow {
    display: grid;
    transform: rotate(90deg);
    transition: transform 0.2s var(--calm, ease);
  }

  .arrow.up {
    transform: rotate(-90deg);
  }

  .group {
    flex-basis: 100%;
  }

  summary {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 0;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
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

  .group .hint {
    margin: 0 0 8px;
    color: var(--muted);
    font-size: 12px;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
