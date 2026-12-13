<script lang="ts">
  // The audiobook being played, while its own screen is closed.
  import { tr } from '../lib/i18n.svelte'
  import AudioArt from './AudioArt.svelte'
  import { thumbUrl } from '../lib/api'
  import Icon from './Icon.svelte'
  import { BACK_SECONDS, FORWARD_SECONDS, player } from '../lib/listen/player.svelte'
  import { timeLeft } from '../lib/listen/timeline'
  import { rise } from '../lib/motion'
  import type { Book } from '../lib/types'

  let { onopen }: { onopen: (book: Book) => void } = $props()

  const t = $derived(player.timeline)
</script>

{#if player.book}
  <section class="mini" aria-label={tr('Audiobook player')} in:rise={{ y: 20 }}>
    <div class="line"><div style:width="{t ? (player.position / t.seconds) * 100 : 0}%"></div></div>
    <button class="what" onclick={() => player.book && onopen(player.book)} title={tr('Open the player')}>
      <span class="cover"><AudioArt title={player.title} art={player.book.cover_key && thumbUrl(player.book.cover_key)} progress={t ? player.position / t.seconds : 0} playing={player.playing} /></span>
      <span class="names">
        <span class="chapter">{player.status === 'error' ? tr('This audiobook cannot be played') : (player.chapter?.title ?? tr('Opening…'))}</span>
        <span class="book">{player.title}{t ? ` · ${tr('{time} left', { time: timeLeft((t.seconds - player.position) / player.speed) })}` : ''}</span>
      </span>
    </button>
    <button class="ghost" onclick={() => player.skip(-BACK_SECONDS)} disabled={!t} title={tr('Back {n} seconds', { n: BACK_SECONDS })} aria-label={tr('Back {n} seconds', { n: BACK_SECONDS })}><Icon name="rewind" size={20} /></button>
    <button class="primary" onclick={() => player.toggle()} disabled={player.status !== 'ready'} aria-label={player.playing ? tr('Pause audiobook') : tr('Play audiobook')}
      ><Icon name={player.playing ? 'pause' : 'play'} size={18} filled /></button
    >
    <button class="ghost" onclick={() => player.skip(FORWARD_SECONDS)} disabled={!t} title={tr('Forward {n} seconds', { n: FORWARD_SECONDS })} aria-label={tr('Forward {n} seconds', { n: FORWARD_SECONDS })}><Icon name="forward" size={20} /></button>
    <button class="ghost" onclick={() => player.close()} title={tr('Save the place and stop')} aria-label={tr('Stop listening')}><Icon name="close" size={16} /></button>
  </section>
{/if}

<style>
  .mini {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 16px;
    border-top: 1px solid var(--border);
    background: var(--surface);
  }

  .line {
    position: absolute;
    inset: -2px 0 auto;
    height: 3px;
    background: var(--border);
  }

  .line div {
    height: 100%;
    background: var(--accent);
  }

  button {
    display: grid;
    place-items: center;
    padding: 8px;
    border-radius: 50%;
  }

  .what {
    flex: 1;
    min-width: 0;
    display: flex;
    justify-content: flex-start;
    gap: 12px;
    padding: 2px 8px 2px 2px;
    border: none;
    border-radius: 8px;
    background: none;
    text-align: left;
  }

  .cover {
    flex: 0 0 calc(44px * var(--audio-ratio));
  }

  .names {
    display: grid;
    min-width: 0;
  }

  .names span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chapter {
    font-weight: 600;
  }

  .book {
    font-size: 12px;
    color: var(--muted);
  }

  .primary {
    width: 40px;
    height: 40px;
  }
</style>
