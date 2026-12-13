<script lang="ts">
  import { tr } from '../lib/i18n.svelte'
  import CollectionTile from '../components/CollectionTile.svelte'
  import { FORMAT_LABEL, isAudio } from '../lib/format'
  import { library } from '../lib/library.svelte'
  import { rise } from '../lib/motion'
  import { formatRoute, nav } from '../lib/nav.svelte'
  import type { Format } from '../lib/types'

  const TINT: Record<Format, string> = {
    epub: '#0f766e',
    pdf: '#b91c1c',
    mobi: '#7c3aed',
    azw3: '#c2410c',
    cbz: '#1d4ed8',
    cbr: '#be185d',
    fb2: '#15803d',
    txt: '#475569',
    docx: '#2563eb',
    odt: '#0891b2',
    rtf: '#9333ea',
    djvu: '#b45309',
    cb7: '#4f46e5',
    cbt: '#db2777',
    audio: '#a16207',
  }

  const formats = $derived([...(library.stats?.by_format ?? [])].filter(([, n]) => n > 0).sort((a, b) => b[1] - a[1]))
  /** Formats Biblion reads that the library has no book in. */
  const others = $derived((Object.keys(FORMAT_LABEL) as Format[]).filter((f) => !formats.some(([own]) => own === f)))
</script>

<div class="screen">
  <header in:rise={{ y: 6 }}>
    <span class="subtitle">{tr('Browse')}</span>
    <h1>{tr('Formats')}</h1>
  </header>
  <div class="grid">
    {#each formats as [format, n], i (format)}
      <div in:rise={{ delay: 40 + i * 50 }}>
        <CollectionTile
          name={tr(FORMAT_LABEL[format])}
          icon={isAudio(format) ? 'headphones' : 'file'}
          count={n}
          query={{ format, sort: 'added_desc' }}
          tint={TINT[format]}
          onclick={() => nav.go(formatRoute(format, tr(FORMAT_LABEL[format])))}
        />
      </div>
    {:else}
      <p class="muted">{tr('No books yet.')}</p>
    {/each}
  </div>
  {#if others.length}
    <section in:rise={{ delay: 120 + formats.length * 50 }}>
      <h2>{tr('Biblion also reads')}</h2>
      <p class="muted">{tr('Put any of these in your library folders and they show up here.')}</p>
      <ul>
        {#each others as format (format)}
          <li style:--tint={TINT[format]}>{tr(FORMAT_LABEL[format])}</li>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  .screen {
    height: 100%;
    overflow-y: auto;
    padding: 22px 28px 40px;
  }

  .subtitle {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--accent);
  }

  h1 {
    margin: 0 0 22px;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 16px;
  }

  section {
    margin-top: 36px;
  }

  h2 {
    margin: 0 0 4px;
    font-family: var(--serif);
    font-size: 18px;
    font-weight: 600;
  }

  section p {
    margin: 0 0 14px;
  }

  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    padding: 7px 14px;
    border: 1px solid color-mix(in srgb, var(--tint) 55%, transparent);
    border-radius: 999px;
    background: color-mix(in srgb, var(--tint) 22%, transparent);
    font-size: 13px;
    font-weight: 600;
  }
</style>
