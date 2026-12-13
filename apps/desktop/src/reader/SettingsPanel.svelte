<script lang="ts">
  import { formatNumber, tr } from '../lib/i18n.svelte'
  import { FONTS, FONT_SIZE, LINE_HEIGHT, THEMES, type FontId, type ThemeId } from './readerSettings'
  import { readerSettings } from './settingsStore.svelte'

  const s = $derived(readerSettings.value)
  const set = readerSettings.update.bind(readerSettings)
</script>

<div class="group">
  <span class="label">{tr('Theme')}</span>
  <div class="themes" role="radiogroup" aria-label={tr('Theme')}>
    {#each Object.entries(THEMES) as [id, theme] (id)}
      <button
        class="theme"
        class:active={s.theme === id}
        style:background={theme.bg}
        style:color={theme.fg}
        role="radio"
        aria-checked={s.theme === id}
        onclick={() => set({ theme: id as ThemeId })}
      >
        Aa<span>{tr(theme.label)}</span>
      </button>
    {/each}
  </div>
</div>

<div class="group">
  <span class="label">{tr('Font')}</span>
  <div class="segmented">
    {#each Object.entries(FONTS) as [id, font] (id)}
      <button
        class:active={s.font === id}
        style:font-family={font.stack ?? 'inherit'}
        onclick={() => set({ font: id as FontId })}>{tr(font.label)}</button
      >
    {/each}
  </div>
</div>

<div class="group">
  <span class="label">{tr('Text size')}</span>
  <div class="stepper">
    <button
      aria-label={tr('Smaller text')}
      disabled={s.fontSize <= FONT_SIZE.min}
      onclick={() => set({ fontSize: s.fontSize - FONT_SIZE.step })}>A−</button
    >
    <span class="value">{s.fontSize}%</span>
    <button
      aria-label={tr('Larger text')}
      disabled={s.fontSize >= FONT_SIZE.max}
      onclick={() => set({ fontSize: s.fontSize + FONT_SIZE.step })}>A+</button
    >
  </div>
</div>

<div class="group">
  <span class="label">{tr('Line spacing')}</span>
  <div class="stepper">
    <button
      aria-label={tr('Less line spacing')}
      disabled={s.lineHeight <= LINE_HEIGHT.min}
      onclick={() => set({ lineHeight: s.lineHeight - LINE_HEIGHT.step })}>−</button
    >
    <span class="value">{formatNumber(s.lineHeight, { minimumFractionDigits: 1 })}</span>
    <button
      aria-label={tr('More line spacing')}
      disabled={s.lineHeight >= LINE_HEIGHT.max}
      onclick={() => set({ lineHeight: s.lineHeight + LINE_HEIGHT.step })}>+</button
    >
  </div>
</div>

<div class="group">
  <span class="label">{tr('Margins')}</span>
  <div class="segmented">
    <button class:active={s.margin === 'narrow'} onclick={() => set({ margin: 'narrow' })}>{tr('Narrow')}</button>
    <button class:active={s.margin === 'normal'} onclick={() => set({ margin: 'normal' })}>{tr('Normal')}</button>
    <button class:active={s.margin === 'wide'} onclick={() => set({ margin: 'wide' })}>{tr('Wide')}</button>
  </div>
</div>

<div class="group">
  <span class="label">{tr('Layout')}</span>
  <div class="segmented">
    <button class:active={s.flow === 'paginated'} onclick={() => set({ flow: 'paginated' })}>{tr('Pages')}</button>
    <button class:active={s.flow === 'scrolled'} onclick={() => set({ flow: 'scrolled' })}>{tr('Scroll')}</button>
  </div>
  <div class="segmented">
    <button
      class:active={s.spread === 'auto'}
      disabled={s.flow === 'scrolled'}
      onclick={() => set({ spread: 'auto' })}
      title={tr('Two pages side by side when the window is wide')}>{tr('Two pages')}</button
    >
    <button class:active={s.spread === 'single'} disabled={s.flow === 'scrolled'} onclick={() => set({ spread: 'single' })}
      >{tr('One page')}</button
    >
  </div>
</div>

<div class="group toggles">
  <label><input type="checkbox" checked={s.justify} onchange={(e) => set({ justify: e.currentTarget.checked })} /> {tr('Justify text')}</label>
  <label
    ><input type="checkbox" checked={s.hyphenate} onchange={(e) => set({ hyphenate: e.currentTarget.checked })} /> {tr('Hyphenation')}</label
  >
</div>

<button class="reset" onclick={() => readerSettings.reset()}>{tr('Reset to defaults')}</button>

<style>
  .group {
    margin-bottom: 18px;
  }

  .label {
    display: block;
    font-size: 12px;
    color: var(--r-muted);
    margin-bottom: 6px;
  }

  button {
    background: var(--r-bg);
    color: var(--r-fg);
    border-color: var(--r-border);
  }

  button:hover:not(:disabled) {
    background: var(--r-hover);
  }

  .themes {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
  }

  .theme {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 8px 4px;
    font-family: var(--serif);
    font-size: 18px;
  }

  .theme:hover:not(:disabled) {
    filter: brightness(0.96);
  }

  .theme span {
    font-family: var(--font);
    font-size: 11px;
  }

  .theme.active,
  .segmented button.active {
    outline: 2px solid var(--r-link);
    outline-offset: -2px;
  }

  .segmented {
    display: flex;
    gap: 4px;
    margin-bottom: 6px;
  }

  .segmented button {
    flex: 1;
    padding: 6px 4px;
  }

  .stepper {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .stepper button {
    width: 48px;
  }

  .value {
    flex: 1;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .toggles label {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 0;
  }

  .reset {
    width: 100%;
  }
</style>
