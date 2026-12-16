<script lang="ts">
  // A page of a book as the settings would show it: colours, light, letters,
  // paragraphs, margins and the bar under it.
  import { i18n, tr } from '../lib/i18n.svelte'
  import { fontStack, lightFilter, themeOf, type ReaderSettings } from './readerSettings'

  let { s }: { s: ReaderSettings } = $props()

  const t = $derived(themeOf(s.theme, s))
  const two = $derived(s.flow === 'paginated' && s.spread === 'auto')
  const now = new Date().toLocaleTimeString(i18n.locale, { hour: '2-digit', minute: '2-digit' })
</script>

<div
  class="preview"
  class:two
  style:--bg={t.bg}
  style:--fg={t.fg}
  style:--muted={t.muted}
  style:--link={t.link}
  style:--side="{s.marginSize * 1.6}%"
  style:filter={lightFilter(s.warmth, s.textBrightness)}
  aria-label={tr('Live preview')}
  role="img"
>
  <div
    class="text"
    lang={i18n.locale}
    style:font-family={fontStack(s) ?? 'var(--serif)'}
    style:font-size="{(s.fontSize / 100) * 15}px"
    style:font-weight={s.fontWeight}
    style:line-height={s.lineHeight}
    style:letter-spacing="{s.letterSpacing}em"
    style:word-spacing="{s.wordSpacing}em"
    style:text-align={s.justify ? 'justify' : 'start'}
    style:hyphens={s.hyphenate ? 'auto' : 'manual'}
    style:max-width="{two ? s.maxWidth * 1.4 : s.maxWidth * 0.7}px"
    style:--gap="{s.ownParagraphs ? s.paragraphSpacing : 0.6}em"
    style:--indent="{s.ownParagraphs ? s.indent : 1.5}em"
  >
    <h4>{tr('Chapter One')}</h4>
    <p class="first">{tr('It was a quiet evening, and the library smelled of paper and rain. Somewhere between the shelves a page turned, as if the books themselves were reading one another in the dark.')}</p>
    <p>{tr('She chose a volume at random, opened it near the middle, and began to read.')}</p>
    <p>{tr('The words were small and close together, and the lamp was low, but the story pulled her in at once, the way a river pulls a leaf.')}</p>
    <p>{tr('Outside, the rain kept on, patient and soft, and nobody came to tell her it was late.')}</p>
  </div>
  <div class="bar">
    <span>{s.showPage ? tr('Page {current} of {total}', { current: 7, total: 312 }) : ''}{#if s.showClock}<b>{now}</b>{/if}</span>
    <span>{s.showPercent ? '2%' : ''}{s.showPercent && s.showTimeLeft ? ' · ' : ''}{s.showTimeLeft ? tr('{time} left in chapter', { time: tr('{m} min', { m: 12 }) }) : ''}</span>
  </div>
</div>

<style>
  .preview {
    container-type: inline-size;
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 300px;
    overflow: hidden;
    border-radius: 6px 14px 14px 6px;
    background: var(--bg);
    color: var(--fg);
    box-shadow:
      inset 10px 0 14px -12px rgb(0 0 0 / 0.45),
      0 14px 34px rgb(0 0 0 / 0.22);
    transition: background 0.25s ease, color 0.25s ease;
  }

  .text {
    flex: 1;
    width: 100%;
    margin: 0 auto;
    padding: 26px var(--side) 0;
    overflow: hidden;
    box-sizing: border-box;
    mask-image: linear-gradient(#000 82%, transparent);
  }

  @container (min-width: 560px) {
    .two .text {
      column-count: 2;
      column-gap: calc(var(--side) * 2 + 16px);
    }
  }

  h4 {
    margin: 0 0 0.8em;
    font-size: 1.45em;
    font-weight: 600;
    text-align: start;
  }

  p {
    margin: 0 0 var(--gap);
    text-indent: var(--indent);
  }

  p.first {
    text-indent: 0;
  }

  .bar {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 18px 12px;
    color: var(--muted);
    font-family: var(--font, system-ui);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }

  .bar b {
    margin-left: 10px;
    color: var(--fg);
    font-weight: 500;
  }
</style>
