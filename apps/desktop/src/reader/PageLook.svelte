<script lang="ts">
  // Theme and brightness of the readers that show pages as pictures, and the
  // way back to how they were.
  import { tr } from '../lib/i18n.svelte'
  import { rangeFill } from '../lib/rangeFill'
  import { BRIGHTNESS, THEMES, type ThemeId } from './readerSettings'

  interface Props {
    theme: ThemeId
    brightness: number
    ontheme: (theme: ThemeId) => void
    onbrightness: (brightness: number) => void
    onreset: () => void
  }

  let { theme, brightness, ontheme, onbrightness, onreset }: Props = $props()
</script>

<span class="label">{tr('Theme')}</span>
<div class="themes">
  {#each Object.entries(THEMES) as [id, t] (id)}
    <button
      class="theme"
      class:on={theme === id}
      style:background={t.bg}
      style:color={t.fg}
      title={tr(t.label)}
      aria-label={tr('{theme} theme', { theme: tr(t.label) })}
      aria-pressed={theme === id}
      onclick={() => ontheme(id as ThemeId)}>Aa</button
    >
  {/each}
</div>

<div class="label row">
  <span>{tr('Brightness')}</span>
  <span class="value">{brightness}%</span>
</div>
<input
  type="range"
  {...BRIGHTNESS}
  value={brightness}
  use:rangeFill={brightness}
  oninput={(e) => onbrightness(Number(e.currentTarget.value))}
  aria-label={tr('Brightness')}
/>

<button class="reset" onclick={onreset}>{tr('Reset to defaults')}</button>

<style>
  .label {
    margin-top: 8px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--r-muted);
  }

  .row {
    display: flex;
    justify-content: space-between;
  }

  .value {
    color: var(--r-fg);
    font-variant-numeric: tabular-nums;
  }

  input {
    width: 100%;
  }

  .themes {
    display: flex;
    gap: 6px;
  }

  /* Each theme is a small page in its own colours. */
  .theme {
    flex: 1;
    padding: 9px 0;
    border-radius: 4px 8px 8px 4px;
    border-color: var(--r-border);
    box-shadow: inset 5px 0 6px -5px rgb(0 0 0 / 0.35);
    font-family: var(--serif);
    font-size: 16px;
  }

  .theme.on {
    border-color: var(--r-link);
    outline: 2px solid var(--r-link);
    outline-offset: 1px;
  }

  .reset {
    width: 100%;
    margin-top: 10px;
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
