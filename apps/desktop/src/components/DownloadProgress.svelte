<script lang="ts">
  // How one download goes, with its buttons. The same everywhere: in its own
  // screen, next to a book or a dictionary, and in the reader.
  import { backendText } from '../lib/api'
  import { downloads } from '../lib/downloads.svelte'
  import { formatBytes } from '../lib/format'
  import { tr } from '../lib/i18n.svelte'
  import type { DownloadItem } from '../lib/types'
  import Icon from './Icon.svelte'

  let { item }: { item: DownloadItem } = $props()

  const fraction = $derived(item.total ? Math.min(1, item.done / item.total) : 0)
  const speed = $derived(downloads.speedOf(item))
  const amount = $derived(item.total ? tr('{done} of {total}', { done: formatBytes(item.done), total: formatBytes(item.total) }) : formatBytes(item.done))
  const stopped = $derived(item.state === 'paused' || item.state === 'failed')
  const word = $derived(
    {
      running: speed > 0 ? tr('{speed}/s', { speed: formatBytes(speed) }) : tr('Downloading…'),
      queued: tr('In line'),
      waiting: tr('No connection. It goes on by itself.'),
      paused: tr('Paused'),
      failed: tr('Could not be downloaded'),
      done: tr('Done'),
    }[item.state],
  )
</script>

<div class="download" class:stopped class:failed={item.state === 'failed'}>
  <div class="bar" role="progressbar" aria-label={tr('Download')} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(fraction * 100)}>
    <div style:width="{fraction * 100}%"></div>
  </div>
  <div class="row">
    <span class="facts"><span>{amount}</span> <span class="state" title={item.error ? backendText(item.error) : undefined}>{word}</span></span>
    {#if stopped}
      <button onclick={() => downloads.resume(item)}><Icon name="play" size={12} filled /> {item.state === 'failed' ? tr('Try again') : tr('Go on')}</button>
    {:else}
      {#if item.state === 'waiting'}<button onclick={() => downloads.resume(item)}>{tr('Try now')}</button>{/if}
      <button onclick={() => downloads.pause(item)}><Icon name="pause" size={12} filled /> {tr('Pause')}</button>
    {/if}
    <button class="quiet" onclick={() => downloads.remove(item)}>{tr('Cancel')}</button>
  </div>
  {#if item.state === 'failed' && item.error}<p class="why" role="alert">{backendText(item.error)}</p>{/if}
</div>

<style>
  .download {
    --line: var(--r-link, var(--accent));
    --ink: var(--r-fg, var(--text));
    --soft: var(--r-muted, var(--muted));
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 100%;
  }

  .bar {
    height: 6px;
    overflow: hidden;
    border-radius: 3px;
    background: color-mix(in srgb, var(--ink) 12%, transparent);
  }

  .bar div {
    height: 100%;
    border-radius: inherit;
    background: var(--line);
    transition: width 240ms linear;
  }

  .stopped .bar div {
    background: var(--soft);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .facts {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 2px 12px;
    font-size: 12.5px;
    color: var(--soft);
    font-variant-numeric: tabular-nums;
  }

  .failed .state {
    color: var(--danger);
  }

  .why {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--soft);
  }

  button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border: 1px solid var(--r-border, var(--border));
    border-radius: 8px;
    background: transparent;
    color: var(--ink);
    font-size: 12.5px;
  }

  button:hover {
    border-color: var(--line);
  }

  .quiet {
    border-color: transparent;
    color: var(--soft);
  }
</style>
