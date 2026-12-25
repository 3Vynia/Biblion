<script lang="ts">
  // How books made of text look: colours and light, the letters, paragraphs,
  // the page and the bar under it. In the reader it comes in tabs; in
  // Settings, all at once.
  import { formatNumber, msg, tr } from '../lib/i18n.svelte'
  import Icon, { type IconName } from '../components/Icon.svelte'
  import {
    BRIGHTNESS,
    DEFAULT_SETTINGS,
    FONTS,
    FONT_SIZE,
    FONT_WEIGHT,
    GROUPS,
    INDENT,
    LETTER_SPACING,
    LINE_HEIGHT,
    MARGIN_SIZE,
    MAX_WIDTH,
    PARAGRAPH_SPACING,
    THEMES,
    WARMTH,
    WORD_SPACING,
    themeOf,
    type FontId,
    type ReaderSettings,
    type ThemeId,
  } from './readerSettings'
  import Segmented from './Segmented.svelte'
  import { readerSettings } from './settingsStore.svelte'
  import Group from './ui/Group.svelte'
  import Slider from './ui/Slider.svelte'
  import Toggle from './ui/Toggle.svelte'
  import { confirm } from '../lib/dialog.svelte'

  /** The book open in the reader, which may have settings of its own. */
  let { wide = false, book = null }: { wide?: boolean; book?: number | null } = $props()

  async function setOwn(on: boolean) {
    if (!on) {
      const ok = await confirm({
        title: tr('Use the settings of every book?'),
        message: tr('This book forgets its own settings and looks like the rest again.'),
        confirmLabel: tr('Use them'),
      })
      if (!ok) return
    }
    readerSettings.setOwn(on)
  }

  const s = $derived(readerSettings.value)
  const set = (patch: Partial<ReaderSettings>) => readerSettings.update(patch)
  const d = DEFAULT_SETTINGS
  const n = (v: number, digits = 1) => formatNumber(v, { minimumFractionDigits: digits, maximumFractionDigits: digits })

  type Tab = 'letters' | 'page' | 'light' | 'bar'
  const TABS: [Tab, string, IconName][] = [
    ['letters', msg('Letters'), 'text'],
    ['page', msg('Page||layout'), 'file'],
    ['light', msg('Light'), 'sparkle'],
    ['bar', msg('Bar||status'), 'info'],
  ]
  let tab = $state<Tab>('letters')

  /** Whether any of these is not as it came. */
  const moved = (keys: (keyof ReaderSettings)[]) => keys.some((k) => s[k] !== d[k])
  const putBack = (keys: (keyof ReaderSettings)[]) => readerSettings.reset(keys)

  const LETTERS: (keyof ReaderSettings)[] = ['font', 'customFont', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'wordSpacing']
  const PARAGRAPHS: (keyof ReaderSettings)[] = ['justify', 'hyphenate', 'ownParagraphs', 'paragraphSpacing', 'indent']
  const PAGE: (keyof ReaderSettings)[] = ['flow', 'spread', 'marginSize', 'maxWidth', 'animated']
  const LIGHT: (keyof ReaderSettings)[] = ['textBrightness', 'warmth', 'guide']
  const BAR: (keyof ReaderSettings)[] = ['showPage', 'showPercent', 'showTimeLeft', 'showClock']

  // Fonts often found on a computer, to pick from or type over.
  const KNOWN_FONTS = [
    'Atkinson Hyperlegible',
    'Bookerly',
    'Charter',
    'EB Garamond',
    'Georgia',
    'Literata',
    'Merriweather',
    'Noto Serif',
    'Noto Sans',
    'OpenDyslexic',
    'Palatino Linotype',
    'Source Serif 4',
    'Times New Roman',
    'Verdana',
  ]
</script>

{#snippet themes()}
  <div class="themes" role="radiogroup" aria-label={tr('Theme')}>
    {#each Object.keys(THEMES) as id (id)}
      {@const t = themeOf(id as ThemeId, s)}
      <button
        class="theme"
        class:on={s.theme === id}
        style:background={t.bg}
        style:color={t.fg}
        role="radio"
        aria-checked={s.theme === id}
        onclick={() => set({ theme: id as ThemeId })}
      >
        <span class="aa">Aa</span><span class="tname">{tr(t.label)}</span>
      </button>
    {/each}
  </div>
  {#if s.theme === 'custom'}
    <div class="colors">
      <label class="pick">
        <input type="color" value={s.customBg} oninput={(e) => set({ customBg: e.currentTarget.value })} />
        <span>{tr('Background')}</span>
      </label>
      <label class="pick">
        <input type="color" value={s.customFg} oninput={(e) => set({ customFg: e.currentTarget.value })} />
        <span>{tr('Letters||colour')}</span>
      </label>
      {#if moved(GROUPS.colors)}<button class="link" onclick={() => putBack(GROUPS.colors)}>{tr('Put back')}</button>{/if}
    </div>
  {/if}
{/snippet}

{#snippet size()}
  <div class="size">
    <button class="a small" aria-label={tr('Smaller text')} disabled={s.fontSize <= FONT_SIZE.min} onclick={() => set({ fontSize: s.fontSize - FONT_SIZE.step })}>A</button>
    <span class="size-value"><strong>{s.fontSize}%</strong><small>{tr('Text size')}</small></span>
    <button class="a large" aria-label={tr('Larger text')} disabled={s.fontSize >= FONT_SIZE.max} onclick={() => set({ fontSize: s.fontSize + FONT_SIZE.step })}>A</button>
  </div>
{/snippet}

{#snippet letters()}
  <Group title={tr('Letters')} onreset={moved(LETTERS) ? () => putBack(LETTERS) : undefined}>
    <div class="fonts" role="radiogroup" aria-label={tr('Font')}>
      {#each Object.entries(FONTS) as [id, font] (id)}
        <button
          class="font"
          class:on={s.font === id}
          role="radio"
          aria-checked={s.font === id}
          style:font-family={id === 'custom' && s.customFont ? `"${s.customFont}"` : (font.stack ?? 'var(--serif)')}
          onclick={() => set({ font: id as FontId })}
        >
          <span class="sample">Ag</span>
          <span class="fname">{tr(font.label)}</span>
        </button>
      {/each}
    </div>
    {#if s.font === 'custom'}
      <label class="field">
        <span>{tr('Name of a font on this computer')}</span>
        <input list="known-fonts" value={s.customFont} placeholder="Georgia" maxlength="80" onchange={(e) => set({ customFont: e.currentTarget.value })} />
        <datalist id="known-fonts">{#each KNOWN_FONTS as f (f)}<option value={f}></option>{/each}</datalist>
      </label>
    {/if}
    {#if wide}
      <Slider label={tr('Text size')} value={s.fontSize} {...FONT_SIZE} initial={d.fontSize} shown="{s.fontSize}%" onchange={(fontSize) => set({ fontSize })} />
    {/if}
    <Slider label={tr('Weight')} value={s.fontWeight} {...FONT_WEIGHT} initial={d.fontWeight} shown={s.fontWeight < 400 ? tr('Light||weight') : s.fontWeight > 500 ? tr('Bold') : s.fontWeight === 400 ? tr('Normal') : tr('Medium')} onchange={(fontWeight) => set({ fontWeight })} />
    <Slider label={tr('Line spacing')} value={s.lineHeight} {...LINE_HEIGHT} initial={d.lineHeight} shown={n(s.lineHeight)} onchange={(lineHeight) => set({ lineHeight })} />
    <Slider label={tr('Between letters')} value={s.letterSpacing} {...LETTER_SPACING} initial={d.letterSpacing} shown={n(s.letterSpacing, 2)} onchange={(letterSpacing) => set({ letterSpacing })} />
    <Slider label={tr('Between words')} value={s.wordSpacing} {...WORD_SPACING} initial={d.wordSpacing} shown={n(s.wordSpacing, 2)} onchange={(wordSpacing) => set({ wordSpacing })} />
  </Group>

  <Group title={tr('Paragraphs')} onreset={moved(PARAGRAPHS) ? () => putBack(PARAGRAPHS) : undefined}>
    <Toggle label={tr('Justify text')} hint={tr('Lines end evenly on the right.')} checked={s.justify} onchange={(justify) => set({ justify })} />
    <Toggle label={tr('Hyphenation')} hint={tr('Long words are split at the end of a line.')} checked={s.hyphenate} onchange={(hyphenate) => set({ hyphenate })} />
    <Toggle label={tr('My own paragraph spacing')} hint={tr('Instead of the one the book brings.')} checked={s.ownParagraphs} onchange={(ownParagraphs) => set({ ownParagraphs })} />
    <Slider label={tr('Between paragraphs')} value={s.paragraphSpacing} {...PARAGRAPH_SPACING} initial={d.paragraphSpacing} shown={n(s.paragraphSpacing)} disabled={!s.ownParagraphs} onchange={(paragraphSpacing) => set({ paragraphSpacing })} />
    <Slider label={tr('First line indent')} value={s.indent} {...INDENT} initial={d.indent} shown={n(s.indent)} disabled={!s.ownParagraphs} onchange={(indent) => set({ indent })} />
  </Group>
{/snippet}

{#snippet page()}
  <Group title={tr('Page||layout')} onreset={moved(PAGE) ? () => putBack(PAGE) : undefined}>
    <Segmented label={tr('Layout')} value={s.flow} onpick={(flow) => set({ flow })} options={[['paginated', msg('Pages'), 'onePage'], ['scrolled', msg('Scroll'), 'scroll']]} />
    {#if s.flow === 'paginated'}
      <Segmented label={tr('Pages at once')} value={s.spread} onpick={(spread) => set({ spread })} options={[['auto', msg('Two pages'), 'twoPages'], ['single', msg('One page'), 'onePage']]} />
    {/if}
    <Slider label={tr('Margins')} value={s.marginSize} {...MARGIN_SIZE} initial={d.marginSize} shown="{s.marginSize}%" onchange={(marginSize) => set({ marginSize })} />
    <Slider label={tr('Longest line')} value={s.maxWidth} {...MAX_WIDTH} initial={d.maxWidth} shown="{s.maxWidth} px" onchange={(maxWidth) => set({ maxWidth })} />
    <Toggle label={tr('Pages slide when they turn')} checked={s.animated} disabled={s.flow === 'scrolled'} onchange={(animated) => set({ animated })} />
  </Group>
{/snippet}

{#snippet light()}
  <Group title={tr('Light')} onreset={moved(LIGHT) ? () => putBack(LIGHT) : undefined}>
    <Slider label={tr('Brightness')} value={s.textBrightness} {...BRIGHTNESS} initial={d.textBrightness} shown="{s.textBrightness}%" onchange={(textBrightness) => set({ textBrightness })} />
    <Slider label={tr('Warmth')} value={s.warmth} {...WARMTH} initial={d.warmth} shown="{s.warmth}%" onchange={(warmth) => set({ warmth })} />
    <p class="note">{tr('A warmer light is kinder to the eyes at night.')}</p>
    <Toggle label={tr('Reading guide')} hint={tr('A band follows the pointer over the line you read, and the rest gets darker. Helps to keep your place.')} checked={s.guide} onchange={(guide) => set({ guide })} />
  </Group>
{/snippet}

{#snippet bar()}
  <Group title={tr('Under the page')} onreset={moved(BAR) ? () => putBack(BAR) : undefined}>
    <Toggle label={tr('Page number')} checked={s.showPage} onchange={(showPage) => set({ showPage })} />
    <Toggle label={tr('How far you are')} hint={tr('In percent of the book.')} checked={s.showPercent} onchange={(showPercent) => set({ showPercent })} />
    <Toggle label={tr('Time left in the chapter')} checked={s.showTimeLeft} onchange={(showTimeLeft) => set({ showTimeLeft })} />
    <Toggle label={tr('Clock')} checked={s.showClock} onchange={(showClock) => set({ showClock })} />
  </Group>
{/snippet}

<div class="text-settings" class:wide>
  {#if wide}
    <div class="lead">
      <span class="label">{tr('Theme')}</span>
      {@render themes()}
    </div>
    <div class="columns">
      <div class="column">{@render letters()}</div>
      <div class="column">{@render page()}{@render light()}{@render bar()}</div>
    </div>
  {:else}
    {#if book !== null}
      <div class="own">
        <Toggle
          label={tr('Only for this book')}
          hint={readerSettings.ownBook !== null ? tr('What you change here stays with this book; the others keep theirs.') : tr('Change how this book looks without touching the others.')}
          checked={readerSettings.ownBook !== null}
          onchange={setOwn}
        />
      </div>
    {/if}
    {@render themes()}
    {@render size()}
    <div class="tabs" role="tablist" aria-label={tr('Reading settings')}>
      {#each TABS as [id, name, icon] (id)}
        <button role="tab" aria-selected={tab === id} class:on={tab === id} onclick={() => (tab = id)}><Icon name={icon} size={15} /> {tr(name)}</button>
      {/each}
    </div>
    <div class="tab-body" role="tabpanel">
      {#if tab === 'letters'}{@render letters()}{:else if tab === 'page'}{@render page()}{:else if tab === 'light'}{@render light()}{:else}{@render bar()}{/if}
    </div>
  {/if}
  <button class="reset" onclick={() => readerSettings.reset(GROUPS.text)}>{tr('Reset to defaults')}</button>
</div>

<style>
  .text-settings {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .label {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--r-muted);
  }

  .lead {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(300px, 100%), 1fr));
    gap: 14px;
    align-items: start;
  }

  .column {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  /* Each theme is a small page in its own colours. */
  .themes {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 7px;
  }

  .theme {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    min-width: 0;
    padding: 10px 2px 7px;
    border: 1px solid var(--r-border);
    border-radius: 5px 10px 10px 5px;
    box-shadow: inset 5px 0 6px -5px rgb(0 0 0 / 0.35);
  }

  .theme.on {
    border-color: var(--r-link);
    outline: 2px solid var(--r-link);
    outline-offset: 1px;
  }

  .aa {
    font-family: var(--serif);
    font-size: 19px;
    line-height: 1.1;
  }

  .tname {
    overflow: hidden;
    max-width: 100%;
    font-size: 10.5px;
    opacity: 0.8;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .colors {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
  }

  .pick {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    cursor: pointer;
  }

  .pick input {
    width: 30px;
    height: 30px;
    padding: 0;
    border: 1px solid var(--r-border);
    border-radius: 50%;
    background: none;
    cursor: pointer;
  }

  .pick input::-webkit-color-swatch-wrapper {
    padding: 2px;
  }

  .pick input::-webkit-color-swatch {
    border: none;
    border-radius: 50%;
  }

  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--r-link);
    font-size: 12px;
    font-weight: 600;
  }

  /* The size, always at hand while reading. */
  .size {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px;
    border-radius: 14px;
    background: color-mix(in srgb, var(--r-fg) 6%, transparent);
  }

  .a {
    display: grid;
    place-items: center;
    width: 44px;
    height: 40px;
    padding: 0;
    border: none;
    border-radius: 10px;
    background: var(--r-bg);
    color: var(--r-fg);
    font-family: var(--serif);
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.15);
  }

  .a.small {
    font-size: 14px;
  }

  .a.large {
    font-size: 22px;
  }

  .a:disabled {
    opacity: 0.4;
  }

  .size-value {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    line-height: 1.15;
  }

  .size-value strong {
    font-size: 16px;
    font-variant-numeric: tabular-nums;
  }

  .size-value small {
    font-size: 11px;
    color: var(--r-muted);
  }

  .tabs {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 2px;
    padding: 3px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--r-fg) 7%, transparent);
  }

  .tabs button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    min-width: 0;
    padding: 7px 2px 6px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: color-mix(in srgb, var(--r-fg) 70%, transparent);
    font-size: 11.5px;
  }

  .tabs button.on {
    background: var(--r-bg);
    color: var(--r-link);
    font-weight: 600;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.18);
  }

  .tab-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .fonts {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 6px;
  }

  .font {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    min-width: 0;
    padding: 8px 2px 6px;
    border: 1px solid var(--r-border);
    border-radius: 10px;
    background: var(--r-bg);
    color: var(--r-fg);
  }

  .font.on {
    border-color: var(--r-link);
    background: color-mix(in srgb, var(--r-link) 12%, var(--r-bg));
    color: var(--r-link);
  }

  .sample {
    font-size: 20px;
    line-height: 1.15;
  }

  .fname {
    overflow: hidden;
    max-width: 100%;
    font-family: var(--sans, inherit);
    font-size: 10.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12px;
    color: var(--r-muted);
  }

  .field input {
    padding: 7px 10px;
    border: 1px solid var(--r-border);
    border-radius: 9px;
    background: var(--r-bg);
    color: var(--r-fg);
    font-size: 13px;
  }

  .note {
    margin: 0;
    font-size: 11.5px;
    color: var(--r-muted);
  }

  .reset {
    padding: 9px;
    border: 1px solid var(--r-border);
    border-radius: 10px;
    background: transparent;
    color: var(--r-muted);
    font-size: 12.5px;
  }

  .reset:hover {
    background: var(--r-hover);
    color: var(--r-fg);
  }

  .wide .themes {
    grid-template-columns: repeat(5, minmax(0, 120px));
  }

  .own {
    margin-bottom: 10px;
    padding: 4px 10px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--r-accent, var(--accent)) 10%, transparent);
  }
</style>
