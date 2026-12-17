<script lang="ts">
  // The search of one screen: it looks only through what the screen shows.
  // Ctrl+F and "/" come here first; the library-wide search is Ctrl+K.
  import Icon from './Icon.svelte'
  import { tr } from '../lib/i18n.svelte'

  interface Props {
    value: string
    /** What is searched, read out and shown while empty. */
    label: string
    /** Wider for screens whose search is their main tool. */
    wide?: boolean
  }

  let { value = $bindable(), label, wide = false }: Props = $props()
  let input = $state<HTMLInputElement>()

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape') return
    // First Escape clears, the second leaves the field; the screen stays.
    e.stopPropagation()
    if (value) value = ''
    else input?.blur()
  }
</script>

<label class="view-search" class:wide class:filled={!!value}>
  <Icon name="search" size={15} />
  <input bind:this={input} bind:value type="search" placeholder={label} aria-label={label} spellcheck="false" autocomplete="off" data-view-search {onkeydown} />
  {#if value}
    <button class="ghost clear" onclick={() => ((value = ''), input?.focus())} aria-label={tr('Clear search')}><Icon name="close" size={13} /></button>
  {:else}
    <kbd aria-hidden="true">Ctrl F</kbd>
  {/if}
</label>

<style>
  .view-search {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 220px;
    max-width: 100%;
    height: 36px;
    padding: 0 6px 0 12px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface);
    color: var(--muted);
    cursor: text;
    transition:
      width 420ms var(--calm, ease),
      border-color 200ms ease,
      box-shadow 260ms ease,
      background 200ms ease;
  }

  .view-search.wide {
    width: 280px;
  }

  /* It opens up when used, and keeps its room while it holds words. */
  .view-search:focus-within,
  .view-search.filled {
    width: 300px;
    border-color: color-mix(in srgb, var(--accent) 60%, var(--border));
    box-shadow: 0 0 0 3px var(--accent-soft);
    color: var(--accent);
  }

  .view-search.filled:not(:focus-within) {
    box-shadow: none;
    background: color-mix(in srgb, var(--accent) 7%, var(--surface));
  }

  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: none;
    outline: none;
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 13.5px;
  }

  input::-webkit-search-cancel-button {
    display: none;
  }

  kbd {
    flex: none;
    padding: 1px 6px;
    border: 1px solid var(--border);
    border-radius: 5px;
    font-family: inherit;
    font-size: 10.5px;
    opacity: 0.8;
    transition: opacity 200ms ease;
  }

  .view-search:focus-within kbd {
    opacity: 0;
  }

  .clear {
    display: grid;
    place-items: center;
    flex: none;
    width: 24px;
    height: 24px;
    padding: 0;
    border-radius: 50%;
    color: var(--muted);
  }

  @media (prefers-reduced-motion: reduce) {
    .view-search {
      transition: none;
    }
  }
</style>
