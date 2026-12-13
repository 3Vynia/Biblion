<script lang="ts">
  import { formatNumber, tr } from '../lib/i18n.svelte'
  import Icon from '../components/Icon.svelte'
  import { FONTS, FONT_SIZE, GROUPS, LINE_HEIGHT, THEMES, type FontId, type ThemeId } from './readerSettings'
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
        class:on={s.theme === id}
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
        class:on={s.font === id}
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
      class="small-a"
      aria-label={tr('Smaller text')}
      disabled={s.fontSize <= FONT_SIZE.min}
      onclick={() => set({ fontSize: s.fontSize - FONT_SIZE.step })}>A</button
    >
    <span class="value">{s.fontSize}%</span>
    <button
      class="large-a"
      aria-label={tr('Larger text')}
      disabled={s.fontSize >= FONT_SIZE.max}
      onclick={() => set({ fontSize: s.fontSize + FONT_SIZE.step })}>A</button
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
    <button class:on={s.margin === 'narrow'} aria-pressed={s.margin === 'narrow'} onclick={() => set({ margin: 'narrow' })}>{tr('Narrow')}</button>
    <button class:on={s.margin === 'normal'} aria-pressed={s.margin === 'normal'} onclick={() => set({ margin: 'normal' })}>{tr('Normal')}</button>
    <button class:on={s.margin === 'wide'} aria-pressed={s.margin === 'wide'} onclick={() => set({ margin: 'wide' })}>{tr('Wide')}</button>
  </div>
</div>

<div class="group">
  <span class="label">{tr('Layout')}</span>
  <div class="segmented">
    <button class:on={s.flow === 'paginated'} aria-pressed={s.flow === 'paginated'} onclick={() => set({ flow: 'paginated' })}><Icon name="onePage" size={15} /> {tr('Pages')}</button>
    <button class:on={s.flow === 'scrolled'} aria-pressed={s.flow === 'scrolled'} onclick={() => set({ flow: 'scrolled' })}><Icon name="scroll" size={15} /> {tr('Scroll')}</button>
  </div>
  <div class="segmented">
    <button
      class:on={s.spread === 'auto'}
      disabled={s.flow === 'scrolled'}
      onclick={() => set({ spread: 'auto' })}
      title={tr('Two pages side by side when the window is wide')}><Icon name="twoPages" size={15} /> {tr('Two pages')}</button
    >
    <button class:on={s.spread === 'single'} aria-pressed={s.spread === 'single'} disabled={s.flow === 'scrolled'} onclick={() => set({ spread: 'single' })}
      ><Icon name="onePage" size={15} /> {tr('One page')}</button
    >
  </div>
</div>

<div class="group toggles">
  <label><input type="checkbox" role="switch" checked={s.justify} onchange={(e) => set({ justify: e.currentTarget.checked })} /> {tr('Justify text')}</label>
  <label
    ><input type="checkbox" role="switch" checked={s.hyphenate} onchange={(e) => set({ hyphenate: e.currentTarget.checked })} /> {tr('Hyphenation')}</label
  >
</div>

<button class="reset" onclick={() => readerSettings.reset(GROUPS.text)}>{tr('Reset to defaults')}</button>

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: 7px;
    margin-bottom: 18px;
  }

  .label {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--r-muted);
  }

  .themes {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }

  /* Each theme is a small page in its own colours. */
  .theme {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 12px 4px 8px;
    border: 1px solid var(--r-border);
    border-radius: 5px 9px 9px 5px;
    box-shadow: inset 5px 0 6px -5px rgb(0 0 0 / 0.35);
    font-family: var(--serif);
    font-size: 20px;
  }

  .theme:hover:not(:disabled) {
    translate: 0 -2px;
  }

  .theme span {
    font-family: var(--font);
    font-size: 11px;
  }

  .theme.on {
    border-color: var(--r-link);
    outline: 2px solid var(--r-link);
    outline-offset: 1px;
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
    gap: 7px;
    min-width: 0;
    padding: 7px 6px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: color-mix(in srgb, var(--r-fg) 72%, transparent);
    font-size: 13px;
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

  .stepper {
    display: flex;
    align-items: center;
    padding: 3px;
    border-radius: 11px;
    background: color-mix(in srgb, var(--r-fg) 8%, transparent);
  }

  .stepper button {
    display: grid;
    place-items: center;
    width: 52px;
    height: 32px;
    padding: 0;
    border: none;
    border-radius: 8px;
    background: var(--r-bg);
    color: var(--r-fg);
    font-size: 17px;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.14);
  }

  .stepper button:hover:not(:disabled) {
    color: var(--r-link);
    background: var(--r-bg);
  }

  .stepper .small-a {
    font-family: var(--serif);
    font-size: 13px;
  }

  .stepper .large-a {
    font-family: var(--serif);
    font-size: 20px;
  }

  .value {
    flex: 1;
    text-align: center;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .toggles {
    gap: 2px;
  }

  .toggles label {
    display: flex;
    flex-direction: row-reverse;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 0;
    cursor: pointer;
  }

  .toggles input {
    -webkit-appearance: none;
    appearance: none;
    position: relative;
    flex-shrink: 0;
    width: 40px;
    height: 23px;
    margin: 0;
    padding: 0;
    border: none;
    border-radius: 12px;
    background: color-mix(in srgb, var(--r-fg) 20%, transparent);
    cursor: pointer;
    transition: background 220ms ease;
  }

  .toggles input::before {
    content: '';
    position: absolute;
    top: 3px;
    left: 3px;
    width: 17px;
    height: 17px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.3);
    transition: transform 260ms var(--ease);
  }

  .toggles input:checked {
    background: var(--r-link);
  }

  .toggles input:checked::before {
    transform: translateX(17px);
  }

  .reset {
    width: 100%;
    padding: 8px;
    border-radius: 9px;
    border-color: var(--r-border);
    background: transparent;
    color: var(--r-muted);
  }

  .reset:hover:not(:disabled) {
    background: var(--r-hover);
    color: var(--r-fg);
  }
</style>
