<script lang="ts">
  // Manga from the extensions made for Mihon, read through the Suwayomi
  // engine that Biblion downloads and runs on this computer.
  import { onMount } from 'svelte'
  import DownloadProgress from '../components/DownloadProgress.svelte'
  import Icon from '../components/Icon.svelte'
  import { errorMessage } from '../lib/api'
  import { confirm } from '../lib/dialog.svelte'
  import { downloads } from '../lib/downloads.svelte'
  import { formatBytes } from '../lib/format'
  import { tr } from '../lib/i18n.svelte'
  import { manga } from '../lib/manga.svelte'
  import { rise } from '../lib/motion'

  const SERVER_SIZE = 182_957_524

  let turnError = $state<string | null>(null)
  const engine = $derived(manga.engine)
  const item = $derived(downloads.items.find((d) => d.kind === 'suwayomi' && d.state !== 'done'))
  const done = $derived(downloads.items.find((d) => d.kind === 'suwayomi' && d.state === 'done'))

  onMount(() => {
    manga.load().catch((e) => (turnError = errorMessage(e)))
  })

  // Once a download seen running ends, the engine is there.
  let fetching = false
  $effect(() => {
    if (item) fetching = true
    else if (fetching && done) {
      fetching = false
      void manga.refresh()
    }
  })

  async function turnOn() {
    turnError = null
    try {
      await manga.set(true)
    } catch (e) {
      turnError = errorMessage(e)
    }
  }

  function download() {
    if (engine) void downloads.add('suwayomi', 'engine', tr('Manga engine'), engine.size)
  }

  async function remove() {
    const ok = await confirm({
      title: tr('Remove the manga engine?'),
      message: tr('Suwayomi and its Java are deleted from Biblion’s data folder, with the extensions and everything it kept. Chapters already in your library stay. You can download it again later.'),
      confirmLabel: tr('Remove engine'),
      danger: true,
    })
    if (ok) await manga.remove()
  }

  const look = $derived(
    !engine
      ? null
      : engine.run === 'running'
        ? { label: tr('Running'), hint: tr('Listening on this computer only.') }
        : engine.run === 'starting'
          ? { label: tr('Waking up…'), hint: tr('The first time takes a little longer.') }
          : { label: tr('Resting'), hint: tr('It only runs while you use it.') },
  )
</script>

<div class="screen">
  <header in:rise={{ y: 6 }}>
    <div>
      <span class="subtitle">{tr('From Mihon’s extensions')}</span>
      <h1>{tr('Manga')}</h1>
    </div>
  </header>

  {#if engine && !manga.enabled}
    <div class="intro" in:rise={{ y: 10 }}>
      <div class="glow"><Icon name="panels" size={40} strokeWidth={1.4} /></div>
      <h2>{tr('Manga from Mihon’s extensions')}</h2>
      <p>{tr('Search and read manga, manhwa and comics from the sources that the extensions made for Mihon open, and keep the chapters you want in your library.')}</p>
      <p class="hint">
        {tr('For that, Biblion downloads Suwayomi, a free engine that runs those extensions on your computer. Biblion brings no extensions: you add the ones you want. You can turn it off in Settings.')}
      </p>
      <button class="primary" onclick={turnOn}>{tr('Turn on manga')}</button>
      {#if turnError}<p class="error">{turnError}</p>{/if}
    </div>
  {:else if engine && !engine.offered}
    <div class="intro" in:rise={{ y: 10 }}>
      <div class="glow"><Icon name="panels" size={40} strokeWidth={1.4} /></div>
      <h2>{tr('Not on this system yet')}</h2>
      <p>{tr('The manga engine can be downloaded for Linux and Windows on 64-bit computers.')}</p>
    </div>
  {:else if engine && !engine.installed}
    <div class="body">
      <section class="engine" in:rise={{ y: 10 }} aria-label={tr('The manga engine')}>
        <div class="crest"><Icon name="panels" size={30} strokeWidth={1.6} /></div>
        <div class="words">
          <h2>{tr('First, the manga engine')}</h2>
          <p>{tr('It is downloaded once and kept in Biblion’s data folder. Both files are checked before they are used.')}</p>
        </div>
        <ul class="parts">
          <li>
            <span class="dot"></span>
            <span><strong>Suwayomi {engine.version}</strong><small>{tr('Runs the extensions · from GitHub · MPL 2.0')}</small></span>
            <span class="size">{formatBytes(SERVER_SIZE)}</span>
          </li>
          <li>
            <span class="dot"></span>
            <span><strong>Java (Eclipse Temurin 25)</strong><small>{tr('What Suwayomi runs on · from Adoptium · GPL 2.0 with the Classpath exception')}</small></span>
            <span class="size">{formatBytes(engine.size - SERVER_SIZE)}</span>
          </li>
        </ul>
        {#if item}
          <DownloadProgress {item} />
        {:else}
          <button class="primary big" onclick={download}><Icon name="save" size={16} /> {tr('Download the engine ({size})', { size: formatBytes(engine.size) })}</button>
        {/if}
      </section>
    </div>
  {:else if engine && look}
    <div class="body">
      <section class="engine ready {engine.run}" in:rise={{ y: 10 }} aria-label={tr('The manga engine')}>
        <div class="crest"><Icon name="panels" size={30} strokeWidth={1.6} /></div>
        <div class="words">
          <h2>{tr('The manga engine')}</h2>
          <p class="run" role="status"><span class="pulse"></span><strong>{look.label}</strong> · {look.hint}</p>
          <p class="hint">Suwayomi {engine.version}</p>
        </div>
        <div class="buttons">
          {#if engine.run === 'stopped'}
            <button class="primary" onclick={() => manga.start()}><Icon name="play" size={14} /> {tr('Start')}</button>
          {:else}
            <button onclick={() => manga.stop()} disabled={engine.run === 'starting'}>{tr('Stop')}</button>
          {/if}
          <button class="ghost danger" onclick={remove} disabled={engine.run === 'starting'}><Icon name="trash" size={14} /> {tr('Remove engine')}</button>
        </div>
        {#if manga.error || engine.error}<p class="error" role="alert">{manga.error ?? engine.error}</p>{/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    overflow-y: auto;
  }

  header {
    padding: 22px 28px 14px;
  }

  .subtitle {
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
  }

  h1 {
    margin: 2px 0 0;
    font-family: var(--serif);
    font-size: 28px;
  }

  .intro {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    max-width: 500px;
    margin: auto;
    padding: 24px;
    text-align: center;
  }

  .intro h2,
  .intro p {
    margin: 0;
  }

  .intro .primary {
    margin-top: 10px;
  }

  .glow {
    display: grid;
    place-items: center;
    width: 120px;
    height: 120px;
    border-radius: 50%;
    color: var(--accent);
    background: radial-gradient(closest-side, color-mix(in srgb, var(--accent) 30%, transparent), transparent);
  }

  .body {
    padding: 6px 28px 40px;
  }

  /* The engine as a machine plate: a crest, its parts, what it is doing. */
  .engine {
    position: relative;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 16px 20px;
    max-width: 720px;
    padding: 24px;
    border: 1px solid var(--border);
    border-radius: 20px;
    background:
      radial-gradient(120% 140% at 0% 0%, color-mix(in srgb, var(--accent) 12%, transparent), transparent 55%),
      var(--surface);
    overflow: hidden;
  }

  .crest {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    border-radius: 18px;
    color: var(--accent-text);
    background: linear-gradient(145deg, color-mix(in srgb, var(--accent) 80%, white), var(--accent));
    box-shadow: 0 10px 24px -10px var(--accent);
  }

  .words h2 {
    margin: 2px 0 6px;
    font-family: var(--serif);
    font-size: 21px;
  }

  .words p {
    margin: 0;
    color: var(--muted);
    line-height: 1.5;
  }

  .parts,
  .engine > :global(.download-progress),
  .engine > .big,
  .buttons,
  .engine > .error {
    grid-column: 1 / -1;
  }

  .parts {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .parts li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 2px;
    border-top: 1px solid var(--border);
  }

  .parts li > span:nth-child(2) {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .parts small {
    color: var(--muted);
    font-size: 12px;
  }

  .parts .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
  }

  .size {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .big {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 10px 18px;
  }

  .run {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .run strong {
    color: var(--text);
  }

  .pulse {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--muted);
  }

  .running .pulse {
    background: #3fae6a;
    box-shadow: 0 0 0 0 color-mix(in srgb, #3fae6a 60%, transparent);
    animation: beat 2.4s var(--calm, ease) infinite;
  }

  .starting .pulse {
    background: var(--accent);
    animation: blink 1s ease-in-out infinite alternate;
  }

  @keyframes beat {
    to {
      box-shadow: 0 0 0 12px transparent;
    }
  }

  @keyframes blink {
    to {
      opacity: 0.3;
    }
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .buttons button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .buttons .danger {
    margin-left: auto;
    color: var(--danger);
  }

  .error {
    margin: 0;
    color: var(--danger);
  }

  @media (prefers-reduced-motion: reduce) {
    .pulse {
      animation: none !important;
    }
  }
</style>
