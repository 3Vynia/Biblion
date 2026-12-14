<script lang="ts">
  // Everything being downloaded, whatever it is.
  import DownloadProgress from '../components/DownloadProgress.svelte'
  import Icon, { type IconName } from '../components/Icon.svelte'
  import { api } from '../lib/api'
  import { downloads, isMoving } from '../lib/downloads.svelte'
  import { formatBytes } from '../lib/format'
  import { msg, tr } from '../lib/i18n.svelte'
  import type { BookId, DownloadItem, DownloadKind } from '../lib/types'

  let { onopen }: { onopen: (id: BookId) => void } = $props()

  const KINDS: Record<DownloadKind, { icon: IconName; label: string }> = {
    gutenberg: { icon: 'reading', label: 'Project Gutenberg' },
    librivox: { icon: 'headphones', label: 'LibriVox' },
    dictionary: { icon: 'define', label: msg('Dictionary') },
    voice: { icon: 'sound', label: msg('Voices') },
  }

  const pending = $derived(downloads.items.filter((d) => d.state !== 'done'))
  const finished = $derived(downloads.items.filter((d) => d.state === 'done'))
  const halted = $derived(pending.filter((d) => !isMoving(d)))
</script>

{#snippet head(d: DownloadItem)}
  <span class="sign" aria-hidden="true"><Icon name={KINDS[d.kind].icon} size={18} /></span>
  <div class="name">
    <strong>{d.title}</strong>
    <span>{tr(KINDS[d.kind].label)}</span>
  </div>
{/snippet}

<div class="downloads">
  <header>
    <div>
      <h1>{tr('Downloads')}</h1>
      <p>{tr('If the connection is cut or you close Biblion, each one goes on later from where it was.')}</p>
    </div>
    {#if downloads.moving.length > 1}
      <button onclick={() => downloads.moving.forEach((d) => downloads.pause(d))}><Icon name="pause" size={14} filled /> {tr('Pause all')}</button>
    {:else if halted.length > 1}
      <button onclick={() => halted.forEach((d) => downloads.resume(d))}><Icon name="play" size={14} filled /> {tr('Go on with all')}</button>
    {/if}
  </header>

  {#if !downloads.items.length}
    <div class="empty">
      <Icon name="save" size={30} />
      <p>{tr('Nothing is being downloaded. Free books, dictionaries and voices show up here.')}</p>
    </div>
  {/if}

  {#if pending.length}
    <ul>
      {#each pending as d (d.kind + d.id)}
        <li>
          <div class="top">{@render head(d)}</div>
          <DownloadProgress item={d} />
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
          <div class="top">
            {@render head(d)}
            <span class="size">{formatBytes(d.done)}</span>
            {#if d.book !== null}
              <button onclick={() => onopen(d.book!)}>{d.kind === 'librivox' ? tr('Listen') : tr('Read')}</button>
            {:else}
              <span class="check"><Icon name="check" size={16} strokeWidth={2.5} /></span>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .downloads {
    max-width: 820px;
  }

  header,
  .done-head,
  .top {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  header {
    justify-content: space-between;
    margin-bottom: 24px;
  }

  h1 {
    margin: 0 0 6px;
  }

  h2 {
    margin: 0;
    font-size: 16px;
  }

  header p {
    margin: 0;
    max-width: 62ch;
    line-height: 1.5;
    color: var(--muted);
  }

  header button {
    flex-shrink: 0;
  }

  button {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 18px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
  }

  .finished li {
    padding: 11px 18px;
    background: transparent;
  }

  .sign {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--accent);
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
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name span,
  .size {
    font-size: 12.5px;
    color: var(--muted);
  }

  .check {
    color: var(--accent);
  }

  .done-head {
    justify-content: space-between;
    margin: 30px 0 12px;
  }

  .link {
    border: none;
    background: none;
    color: var(--accent);
    font-size: 13px;
  }

  .empty {
    display: grid;
    justify-items: center;
    gap: 12px;
    padding: 70px 20px;
    color: var(--muted);
    text-align: center;
  }
</style>
