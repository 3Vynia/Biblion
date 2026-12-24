<script lang="ts">
  // Everything being downloaded, whatever it is: the one on its way at the
  // top, then the line in order, then what has ended.
  import Icon, { type IconName } from '../components/Icon.svelte'
  import { api, backendText } from '../lib/api'
  import { downloads, isMoving, amountOf, sizeOf } from '../lib/downloads.svelte'
  import { formatBytes } from '../lib/format'
  import { msg, tr, trn } from '../lib/i18n.svelte'
  import type { BookId, DownloadItem, DownloadKind } from '../lib/types'

  let { onopen }: { onopen: (id: BookId) => void } = $props()

  const KINDS: Record<DownloadKind, { icon: IconName; label: string }> = {
    gutenberg: { icon: 'reading', label: 'Project Gutenberg' },
    librivox: { icon: 'headphones', label: 'LibriVox' },
    dictionary: { icon: 'define', label: msg('Dictionary') },
    voice: { icon: 'sound', label: msg('Voices') },
    catalog: { icon: 'globe', label: msg('Catalog') },
    suwayomi: { icon: 'panels', label: msg('Manga engine') },
    manga: { icon: 'panels', label: msg('Manga chapter') },
  }

  // The one moving first, then the line as the backend keeps it.
  const pending = $derived(
    downloads.items.filter((d) => d.state !== 'done').sort((a, b) => Number(b.state === 'running') - Number(a.state === 'running')),
  )
  const finished = $derived(downloads.items.filter((d) => d.state === 'done'))
  const halted = $derived(pending.filter((d) => !isMoving(d)))
  const left = $derived(downloads.moving.reduce((n, d) => n + (d.kind === 'manga' ? 0 : Math.max(0, d.total - d.done)), 0))

  const fractionOf = (d: DownloadItem) => (d.total ? Math.min(1, d.done / d.total) : 0)
  const percentOf = (d: DownloadItem) => Math.floor(fractionOf(d) * 100)
  const stopped = (d: DownloadItem) => d.state === 'paused' || d.state === 'failed'

  function stateWord(d: DownloadItem) {
    const speed = downloads.speedOf(d)
    return {
      running: speed > 0 && d.kind !== 'manga' ? tr('{speed}/s', { speed: formatBytes(speed) }) : tr('Downloading…'),
      queued: tr('In line'),
      waiting: tr('No connection. It goes on by itself.'),
      paused: tr('Paused'),
      failed: tr('Could not be downloaded'),
      done: tr('Done'),
    }[d.state]
  }

  /** "About 3 min left", once the speed is known. */
  function timeLeft(d: DownloadItem): string | null {
    const speed = downloads.speedOf(d)
    if (d.state !== 'running' || speed <= 0 || !d.total) return null
    const s = (d.total - d.done) / speed
    if (s < 60) return tr('Less than a minute left')
    if (s < 3600) return trn(Math.round(s / 60), 'About {n} minute left', 'About {n} minutes left')
    return trn(Math.round(s / 3600), 'About {n} hour left', 'About {n} hours left')
  }

  const amount = amountOf
</script>

{#snippet sign(d: DownloadItem, size: number)}
  <span class="sign" style:--p={fractionOf(d)} style:--s="{size}px" class:moving={d.state === 'running'} aria-hidden="true">
    <Icon name={KINDS[d.kind].icon} size={Math.round(size * 0.42)} />
  </span>
{/snippet}

{#snippet buttons(d: DownloadItem)}
  {#if stopped(d)}
    <button class="act" onclick={() => downloads.resume(d)}><Icon name="play" size={12} filled /> {d.state === 'failed' ? tr('Try again') : tr('Go on')}</button>
  {:else}
    {#if d.state === 'waiting'}<button class="act" onclick={() => downloads.resume(d)}>{tr('Try now')}</button>{/if}
    <button class="act" onclick={() => downloads.pause(d)}><Icon name="pause" size={12} filled /> {tr('Pause')}</button>
  {/if}
  <button class="act quiet" onclick={() => downloads.remove(d)}>{tr('Cancel')}</button>
{/snippet}

<div class="screen">
<div class="downloads">
  <header>
    <div>
      <h1>{tr('Downloads')}</h1>
      {#if downloads.moving.length}
        <p>{trn(downloads.moving.length, '{size} left in {n} download', '{size} left in {n} downloads', { size: formatBytes(left) })}</p>
      {/if}
    </div>
    {#if downloads.moving.length > 1}
      <button class="act" onclick={() => downloads.moving.forEach((d) => downloads.pause(d))}><Icon name="pause" size={13} filled /> {tr('Pause all')}</button>
    {:else if halted.length > 1}
      <button class="act" onclick={() => halted.forEach((d) => downloads.resume(d))}><Icon name="play" size={13} filled /> {tr('Go on with all')}</button>
    {/if}
  </header>

  {#if !downloads.items.length}
    <div class="empty">
      <span class="empty-sign"><Icon name="save" size={28} /></span>
      <p>{tr('Nothing is being downloaded. Free books, dictionaries and voices show up here.')}</p>
    </div>
  {/if}

  {#if pending.length}
    <ul class="pending">
      {#each pending as d, i (d.kind + d.id)}
        {@const lead = i === 0}
        <li class:lead class:stopped={stopped(d)} class:failed={d.state === 'failed'}>
          <div class="row">
            {@render sign(d, lead ? 64 : 42)}
            <div class="name">
              <strong>{d.title}</strong>
              <span>{tr(KINDS[d.kind].label)}</span>
            </div>
            {#if lead}
              <span class="percent" aria-hidden="true">{percentOf(d)}<small>%</small></span>
            {:else}
              <span class="pill" class:warn={d.state === 'waiting' || d.state === 'failed'} title={d.error ? backendText(d.error) : undefined}>{stateWord(d)}</span>
              <span class="size">{sizeOf(d)}</span>
              <div class="tools">{@render buttons(d)}</div>
            {/if}
          </div>
          <div class="bar" class:thin={!lead} role="progressbar" aria-label={tr('Download')} aria-valuemin="0" aria-valuemax="100" aria-valuenow={percentOf(d)}>
            <div style:width="{fractionOf(d) * 100}%"></div>
          </div>
          {#if lead}
            <div class="row facts">
              <span class="fact">{amount(d)}</span>
              <span class="fact state" title={d.error ? backendText(d.error) : undefined}>{stateWord(d)}</span>
              {#if timeLeft(d)}<span class="fact">{timeLeft(d)}</span>{/if}
              <div class="tools">{@render buttons(d)}</div>
            </div>
          {/if}
          {#if d.state === 'failed' && d.error}<p class="why" role="alert">{backendText(d.error)}</p>{/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if finished.length}
    <div class="done-head">
      <h2>{tr('Finished||downloads')}</h2>
      <button class="link" onclick={() => api.clearDownloads()}>{tr('Clear the list')}</button>
    </div>
    <ul class="finished">
      {#each finished as d (d.kind + d.id)}
        <li>
          <span class="tick" aria-hidden="true"><Icon name="check" size={14} strokeWidth={2.6} /></span>
          <div class="name">
            <strong>{d.title}</strong>
            <span>{tr(KINDS[d.kind].label)}</span>
          </div>
          <span class="size">{sizeOf(d)}</span>
          {#if d.book !== null}
            <button class="act" onclick={() => onopen(d.book!)}>{d.kind === 'librivox' ? tr('Listen') : tr('Read')}</button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>
</div>

<style>
  .screen {
    height: 100%;
    overflow-y: auto;
    padding: 24px 28px 48px;
  }

  .downloads {
    display: flex;
    flex-direction: column;
    min-height: 100%;
  }

  header {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 22px;
  }

  h1 {
    margin: 0;
    font-family: var(--serif);
    font-size: 28px;
    font-weight: 600;
  }

  header p {
    margin: 4px 0 0;
    color: var(--accent);
    font-size: 14px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  h2 {
    margin: 0;
    font-size: 15px;
  }

  ul {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* ── On its way, and in line ── */
  .pending {
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 18px;
    background: var(--surface);
  }

  .pending li {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 18px;
  }

  .pending li + li {
    border-top: 1px solid var(--border);
  }

  .pending li.lead {
    gap: 14px;
    padding: 22px 22px 18px;
    background:
      radial-gradient(120% 160% at 100% 0%, color-mix(in srgb, var(--accent) 12%, transparent), transparent 60%),
      var(--surface);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }

  /* The kind of download, ringed by how far it has come. */
  .sign {
    position: relative;
    display: grid;
    flex: none;
    place-items: center;
    width: var(--s);
    height: var(--s);
    border-radius: 50%;
    background:
      radial-gradient(closest-side, var(--surface) calc(100% - 4px), transparent calc(100% - 3px)),
      conic-gradient(var(--accent) calc(var(--p) * 360deg), var(--surface-2) 0);
    color: var(--accent);
  }

  .stopped .sign {
    background:
      radial-gradient(closest-side, var(--surface) calc(100% - 4px), transparent calc(100% - 3px)),
      conic-gradient(var(--muted) calc(var(--p) * 360deg), var(--surface-2) 0);
    color: var(--muted);
  }

  .name {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 2px;
  }

  .name strong {
    overflow: hidden;
    font-size: 14.5px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .lead .name strong {
    font-size: 19px;
  }

  .name span,
  .size {
    font-size: 12.5px;
    color: var(--muted);
  }

  .size {
    min-width: 64px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .percent {
    font-size: 40px;
    font-weight: 650;
    line-height: 1;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }

  .percent small {
    margin-left: 2px;
    font-size: 18px;
    font-weight: 600;
    color: var(--muted);
  }

  .bar {
    height: 10px;
    overflow: hidden;
    border-radius: 999px;
    background: var(--surface-2);
  }

  .bar.thin {
    display: none;
  }

  .stopped .bar.thin {
    display: block;
    height: 4px;
    margin-left: 56px;
  }

  .bar div {
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 240ms linear;
  }

  .stopped .bar div {
    background: var(--muted);
  }

  .facts {
    flex-wrap: wrap;
    gap: 6px 18px;
  }

  .fact {
    font-size: 13px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .fact.state {
    color: var(--text);
    font-weight: 600;
  }

  .failed .fact.state {
    color: var(--danger);
  }

  .tools {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }

  .pill {
    padding: 3px 10px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
  }

  .pill.warn {
    background: color-mix(in srgb, var(--danger) 14%, transparent);
    color: var(--danger);
  }

  .why {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--muted);
  }

  .act {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--bg);
    color: var(--text);
    font-size: 12.5px;
    white-space: nowrap;
  }

  .act:hover {
    border-color: var(--accent);
  }

  .act.quiet {
    border-color: transparent;
    background: none;
    color: var(--muted);
  }

  .act.quiet:hover {
    color: var(--danger);
  }

  /* ── Ended ── */
  .done-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 30px 4px 10px;
  }

  .finished li {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 14px;
    border-radius: 12px;
  }

  .finished li:hover {
    background: var(--surface);
  }

  .tick {
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent);
  }

  .link {
    border: none;
    background: none;
    color: var(--accent);
    font-size: 13px;
    font-weight: 600;
  }

  .empty {
    flex: 1;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 14px;
    padding: 80px 20px;
    color: var(--muted);
    text-align: center;
  }

  .empty-sign {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    border-radius: 50%;
    background: var(--surface);
  }

  .empty p {
    max-width: 44ch;
    margin: 0;
    line-height: 1.5;
  }

  @media (max-width: 640px) {
    .pending li:not(.lead) .row {
      flex-wrap: wrap;
    }

    .size {
      display: none;
    }
  }
</style>
