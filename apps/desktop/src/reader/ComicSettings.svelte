<script lang="ts">
  // How comics are shown. Used by the comic reader and by Settings.
  import { msg, tr } from '../lib/i18n.svelte'
  import type { ComicDirection, ComicFit, ComicMode, ComicSpread } from './readerSettings'
  import { readerSettings } from './settingsStore.svelte'

  const s = $derived(readerSettings.value)
  const set = readerSettings.update.bind(readerSettings)

  const MODES: [ComicMode, string][] = [
    ['pages', msg('Pages')],
    ['strip', msg('Strip')],
  ]
  const FITS: [ComicFit, string][] = [
    ['screen', msg('Screen')],
    ['width', msg('Width')],
    ['height', msg('Height')],
  ]
  const SPREADS: [ComicSpread, string][] = [
    ['auto', msg('Two pages')],
    ['single', msg('One page')],
  ]
  const DIRECTIONS: [ComicDirection, string][] = [
    ['ltr', msg('Left to right')],
    ['rtl', msg('Manga (right to left)')],
  ]
</script>

<div class="comic">
  <span class="label">{tr('Layout')}</span>
  <div class="segmented">
    {#each MODES as [id, label] (id)}
      <button class:on={s.comicMode === id} onclick={() => set({ comicMode: id })}>{tr(label)}</button>
    {/each}
  </div>
  {#if s.comicMode === 'pages'}
    <span class="label">{tr('Fit')}</span>
    <div class="segmented">
      {#each FITS as [id, label] (id)}
        <button class:on={s.comicFit === id} onclick={() => set({ comicFit: id })}>{tr(label)}</button>
      {/each}
    </div>
    <span class="label">{tr('Spread')}</span>
    <div class="segmented">
      {#each SPREADS as [id, label] (id)}
        <button class:on={s.comicSpread === id} onclick={() => set({ comicSpread: id })}>{tr(label)}</button>
      {/each}
    </div>
  {/if}
  <span class="label">{tr('Direction')}</span>
  <div class="segmented column">
    {#each DIRECTIONS as [id, label] (id)}
      <button class:on={s.comicDirection === id} onclick={() => set({ comicDirection: id })}>{tr(label)}</button>
    {/each}
  </div>
</div>

<style>
  .comic {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .label {
    margin-top: 6px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--r-muted);
  }

  .segmented {
    display: flex;
    gap: 4px;
  }

  .segmented.column {
    flex-direction: column;
  }

  .segmented button {
    flex: 1;
    padding: 6px 8px;
    border-radius: 8px;
    background: transparent;
    color: var(--r-fg);
    border-color: var(--r-border);
    font-size: 13px;
  }

  .segmented button.on {
    border-color: var(--r-link);
    box-shadow: inset 0 0 0 1px var(--r-link);
    font-weight: 600;
  }
</style>
