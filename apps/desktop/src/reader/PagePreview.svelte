<script lang="ts">
  // Pages that are pictures as the settings would show them: a comic, a PDF
  // page or a scan, on their background, in their colour and light.
  import { tr } from '../lib/i18n.svelte'
  import { pageFilter, themeOf, type PageColor, type ReaderSettings, type ThemeId } from './readerSettings'

  interface Props {
    kind: 'comic' | 'scan' | 'pdf'
    s: ReaderSettings
    theme: ThemeId
    color: PageColor
    brightness: number
    contrast: number
    /** Two pages side by side, one, or a strip going down. */
    layout: 'two' | 'one' | 'strip'
    rtl?: boolean
  }

  let { kind, s, theme, color, brightness, contrast, layout, rtl = false }: Props = $props()

  const t = $derived(themeOf(theme, s))
  const filter = $derived(pageFilter(color, brightness, contrast))
  const pages = $derived(layout === 'two' ? [0, 1] : layout === 'strip' ? [0, 1, 2] : [0])
</script>

<div class="stage {layout} {kind}" class:rtl style:background={t.bg} role="img" aria-label={tr('Live preview')}>
  {#each pages as i (i)}
    <div class="page" style:filter>
      {#if kind === 'comic'}
        <div class="panels">
          <span class="p a{(i + 1) % 3}"></span><span class="p b{i % 2}"></span><span class="p c"></span><span class="p d{(i + 2) % 3}"></span>
        </div>
      {:else}
        <div class="print">
          {#if kind === 'pdf' && i === 0}<span class="h"></span>{/if}
          {#each { length: kind === 'scan' ? 13 : 9 }, l (l)}<span class="line" style:width="{l % 5 === 4 ? 62 : 96 - ((l * 7) % 9)}%"></span>{/each}
          {#if kind === 'pdf'}<span class="figure"></span>{/if}
        </div>
      {/if}
    </div>
  {/each}
  {#if layout !== 'strip' && kind === 'comic'}
    <span class="way" style:color={t.muted}>{rtl ? '←' : '→'}</span>
  {/if}
</div>

<style>
  .stage {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    height: 100%;
    box-sizing: border-box;
    min-height: 300px;
    padding: 22px;
    overflow: hidden;
    border-radius: 14px;
    box-shadow: 0 14px 34px rgb(0 0 0 / 0.22);
    transition: background 0.25s ease;
  }

  .rtl {
    flex-direction: row-reverse;
  }

  .strip {
    flex-direction: column;
    justify-content: flex-start;
    gap: 6px;
    mask-image: linear-gradient(#000 75%, transparent);
  }

  .page {
    flex: none;
    aspect-ratio: 2 / 3;
    width: min(62%, 200px);
    padding: 7%;
    border-radius: 2px;
    background: #f7f2e6;
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.3);
    transition: filter 0.2s ease;
  }

  .two .page {
    width: min(46%, 190px);
  }

  .strip .page {
    width: 46%;
  }

  .scan .page {
    background: #ece3cc;
  }

  .panels {
    display: grid;
    grid-template: 1fr 1.3fr 1fr / 1fr 1fr;
    gap: 5%;
    height: 100%;
  }

  .p {
    border: 2px solid #1d1a17;
    border-radius: 2px;
  }

  .a0 { background: linear-gradient(160deg, #5aa0d6, #2f6ea8 60%, #f0c24b 60%); }
  .a1 { background: linear-gradient(200deg, #e5734e, #b23f2a 55%, #2d2a26 55%); }
  .a2 { background: linear-gradient(120deg, #7cc28a, #3e8a55 50%, #f6e7b6 50%); }
  .b0 { background: radial-gradient(circle at 40% 45%, #f2c84b 0 18%, #3d6fa8 19%); }
  .b1 { background: radial-gradient(circle at 60% 40%, #fff 0 14%, #c2553a 15%); }
  .c {
    grid-column: 1 / -1;
    background:
      radial-gradient(ellipse at 30% 70%, #2d2a26 0 22%, transparent 23%),
      linear-gradient(180deg, #f2a65a, #c45e3b);
  }
  .d0 { background: #2f6ea8; }
  .d1 { background: linear-gradient(90deg, #f6e7b6 50%, #3e8a55 50%); }
  .d2 { background: #b23f2a; }

  .print {
    display: flex;
    flex-direction: column;
    gap: 7%;
    height: 100%;
    padding-top: 6%;
  }

  .scan .print {
    gap: 5%;
  }

  .line {
    height: 3px;
    border-radius: 2px;
    background: #3a332b;
    opacity: 0.8;
  }

  .scan .line {
    opacity: 0.55;
  }

  .h {
    width: 55%;
    height: 7px;
    margin-bottom: 4%;
    border-radius: 2px;
    background: #1d1a17;
  }

  .figure {
    flex: 1;
    margin-top: 4%;
    border-radius: 3px;
    background: linear-gradient(135deg, #3f7fb5 0 45%, #e2794f 45% 72%, #f2c84b 72%);
  }

  .way {
    position: absolute;
    bottom: 8px;
    font-size: 16px;
  }
</style>
