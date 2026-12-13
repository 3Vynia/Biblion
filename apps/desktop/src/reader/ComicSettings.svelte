<script lang="ts">
  // How comics are shown. Used by the comic reader and by Settings.
  import { msg, tr } from '../lib/i18n.svelte'
  import Icon, { type IconName } from '../components/Icon.svelte'
  import type { ComicDirection, ComicFit, ComicMode, ComicSpread } from './readerSettings'
  import { readerSettings } from './settingsStore.svelte'

  const s = $derived(readerSettings.value)
  const set = readerSettings.update.bind(readerSettings)

  const MODES: [ComicMode, string, IconName][] = [
    ['pages', msg('Pages'), 'twoPages'],
    ['strip', msg('Strip'), 'strip'],
  ]
  const FITS: [ComicFit, string, IconName][] = [
    ['screen', msg('Screen'), 'fitScreen'],
    ['width', msg('Width'), 'fitWidth'],
    ['height', msg('Height'), 'fitHeight'],
  ]
  const SPREADS: [ComicSpread, string, IconName][] = [
    ['auto', msg('Two pages'), 'twoPages'],
    ['single', msg('One page'), 'onePage'],
  ]
  const DIRECTIONS: [ComicDirection, string, IconName][] = [
    ['ltr', msg('Left to right'), 'arrowRight'],
    ['rtl', msg('Manga (right to left)'), 'arrowLeft'],
  ]
</script>

<div class="comic">
  <span class="label">{tr('Layout')}</span>
  <div class="segmented">
    {#each MODES as [id, label, icon] (id)}
      <button class:on={s.comicMode === id} aria-pressed={s.comicMode === id} onclick={() => set({ comicMode: id })}><Icon name={icon} size={15} /> {tr(label)}</button>
    {/each}
  </div>
  {#if s.comicMode === 'pages'}
    <span class="label">{tr('Fit')}</span>
    <div class="segmented">
      {#each FITS as [id, label, icon] (id)}
        <button class:on={s.comicFit === id} aria-pressed={s.comicFit === id} onclick={() => set({ comicFit: id })}><Icon name={icon} size={15} /> {tr(label)}</button>
      {/each}
    </div>
    <span class="label">{tr('Spread')}</span>
    <div class="segmented">
      {#each SPREADS as [id, label, icon] (id)}
        <button class:on={s.comicSpread === id} aria-pressed={s.comicSpread === id} onclick={() => set({ comicSpread: id })}><Icon name={icon} size={15} /> {tr(label)}</button>
      {/each}
    </div>
  {/if}
  <span class="label">{tr('Direction')}</span>
  <div class="segmented column">
    {#each DIRECTIONS as [id, label, icon] (id)}
      <button class:on={s.comicDirection === id} aria-pressed={s.comicDirection === id} onclick={() => set({ comicDirection: id })}><Icon name={icon} size={15} /> {tr(label)}</button>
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
    margin-top: 8px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--r-muted);
  }

  .label:first-child {
    margin-top: 0;
  }

  .segmented {
    display: flex;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    background: color-mix(in srgb, var(--r-fg) 8%, transparent);
  }

  .segmented button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    min-width: 0;
    padding: 7px 4px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: color-mix(in srgb, var(--r-fg) 72%, transparent);
    font-size: 12.5px;
  }

  .segmented button:hover:not(:disabled, .on) {
    background: var(--r-hover, transparent);
    color: var(--r-fg);
  }

  .segmented button.on {
    background: color-mix(in srgb, var(--r-link) 13%, var(--r-bg));
    color: var(--r-link);
    font-weight: 600;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.18);
  }

  /* Side by side when there is room, stacked in the reader's narrow panel. */
  .segmented.column {
    flex-wrap: wrap;
  }

  .segmented.column button {
    flex-basis: 200px;
  }
</style>
