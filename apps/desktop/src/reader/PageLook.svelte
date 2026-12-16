<script lang="ts">
  // The readers that show pages as pictures: the background around them, the
  // colour, brightness and contrast of the pages, and the way back.
  import { tr } from '../lib/i18n.svelte'
  import { BRIGHTNESS, CONTRAST, PAGE_COLORS, pageFilter, THEMES, themeOf, type PageColor, type ThemeId } from './readerSettings'
  import { readerSettings } from './settingsStore.svelte'
  import Group from './ui/Group.svelte'
  import Slider from './ui/Slider.svelte'

  interface Props {
    theme: ThemeId
    color: PageColor
    brightness: number
    contrast: number
    ontheme: (theme: ThemeId) => void
    oncolor: (color: PageColor) => void
    onbrightness: (brightness: number) => void
    oncontrast: (contrast: number) => void
    onreset: () => void
  }

  let { theme, color, brightness, contrast, ontheme, oncolor, onbrightness, oncontrast, onreset }: Props = $props()
</script>

<Group title={tr('Around the pages')}>
  <div class="themes">
    {#each Object.keys(THEMES) as id (id)}
      {@const t = themeOf(id as ThemeId, readerSettings.value)}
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
</Group>

<Group title={tr('Page colour')}>
  <div class="colors" role="group" aria-label={tr('Page colour')}>
    {#each Object.entries(PAGE_COLORS) as [id, c] (id)}
      <button class="color" class:on={color === id} aria-pressed={color === id} onclick={() => oncolor(id as PageColor)}>
        <span class="sample" style:filter={pageFilter(id as PageColor, 100)} aria-hidden="true"></span>
        {tr(c.label)}
      </button>
    {/each}
  </div>
  <Slider label={tr('Brightness')} value={brightness} {...BRIGHTNESS} initial={100} shown="{brightness}%" onchange={onbrightness} />
  <Slider label={tr('Contrast')} value={contrast} {...CONTRAST} initial={100} shown="{contrast}%" onchange={oncontrast} />
</Group>

<button class="reset" onclick={onreset}>{tr('Reset to defaults')}</button>

<style>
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

  .colors {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 4px;
  }

  .color {
    display: grid;
    justify-items: center;
    gap: 5px;
    min-width: 0;
    padding: 5px 0;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--r-muted);
    font-size: 11px;
  }

  .color:hover:not(:disabled, .on) {
    background: var(--r-hover);
    color: var(--r-fg);
  }

  .color.on {
    background: color-mix(in srgb, var(--r-link) 13%, transparent);
    color: var(--r-link);
    font-weight: 600;
  }

  /* A tiny printed page, a little yellowed, with a picture and two lines. */
  .sample {
    width: 34px;
    height: 44px;
    border-radius: 3px;
    background:
      linear-gradient(135deg, #3f7fb5 0 45%, #e2794f 45% 72%, #f2c84b 72%) 5px 5px / 24px 20px no-repeat,
      linear-gradient(#2a2622, #2a2622) 5px 30px / 24px 2px no-repeat,
      linear-gradient(#2a2622, #2a2622) 5px 35px / 16px 2px no-repeat,
      #f5f1e6;
  }

  .reset {
    width: 100%;
    margin-top: 2px;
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
