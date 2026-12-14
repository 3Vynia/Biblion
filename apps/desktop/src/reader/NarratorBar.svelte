<script lang="ts">
  // The controls of the voice, under the page.
  import { tr } from '../lib/i18n.svelte'
  import Icon from '../components/Icon.svelte'
  import { narrator } from '../lib/narrator/narrator.svelte'
  import { VOICE_SPEED } from '../lib/narrator/settings'
  import { formatNumber } from '../lib/i18n.svelte'
  import { rise } from '../lib/motion'
  import { ui } from '../lib/uiSettings.svelte'

  interface Props {
    /** The page shows what is being read. */
    following: boolean
    onfollow: () => void
    onhere: () => void
    onsettings: () => void
    settingsOpen: boolean
  }

  let { following, onfollow, onhere, onsettings, settingsOpen }: Props = $props()

  const speed = $derived(ui.value.voice.speed)

  function pace(by: 1 | -1) {
    ui.update({ voice: { ...ui.value.voice, speed: speed + by * VOICE_SPEED.step } })
    narrator.changed()
  }
</script>

<div class="narrator" role="region" aria-label={tr('Reading aloud')} in:rise={{ y: 14, duration: 240 }}>
  {#if narrator.error}
    <p class="problem" role="alert">{narrator.error}</p>
    <button class="icon" onclick={() => (narrator.error = null)} aria-label={tr('Close')}><Icon name="close" size={16} /></button>
  {:else}
    <div class="group">
      <button class="icon" onclick={() => narrator.previousSentence()} title={tr('Previous sentence')} aria-label={tr('Previous sentence')}><Icon name="skip-back" size={16} /></button>
      <button
        class="play"
        class:waiting={narrator.waiting}
        onclick={() => narrator.toggle()}
        title={narrator.status === 'playing' ? tr('Pause (Space)') : tr('Go on (Space)')}
        aria-label={narrator.status === 'playing' ? tr('Pause reading') : tr('Go on reading')}
      >
        <Icon name={narrator.status === 'playing' ? 'pause' : 'play'} size={18} filled />
      </button>
      <button class="icon" onclick={() => narrator.nextSentence()} title={tr('Next sentence')} aria-label={tr('Next sentence')}><Icon name="skip-forward" size={16} /></button>
    </div>
    {#if following}
      <p class="sentence">{narrator.sentence}</p>
    {:else}
      <div class="lost">
        <button class="text" onclick={onfollow}>{tr('Back to the voice')}</button>
        <button class="text" onclick={onhere}>{tr('Read from this page')}</button>
      </div>
    {/if}
    <div class="group" role="group" aria-label={tr('Speed')}>
      <button class="icon small" onclick={() => pace(-1)} disabled={speed <= VOICE_SPEED.min} aria-label={tr('Slower')}><Icon name="minus" size={14} /></button>
      <span class="speed">{formatNumber(speed)}×</span>
      <button class="icon small" onclick={() => pace(1)} disabled={speed >= VOICE_SPEED.max} aria-label={tr('Faster')}><Icon name="plus" size={14} /></button>
    </div>
    <div class="group">
      <button class="icon" class:on={settingsOpen} onclick={onsettings} title={tr('Voice settings')} aria-label={tr('Voice settings')}><Icon name="settings" size={16} /></button>
      <button class="icon" onclick={() => narrator.stop()} title={tr('Stop reading aloud (L)')} aria-label={tr('Stop reading aloud')}><Icon name="close" size={16} /></button>
    </div>
  {/if}
</div>

<style>
  .narrator {
    /* Below the page and not over it: the voice reads the last lines too. */
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px max(12px, (100% - 860px) / 2);
    border-top: 1px solid var(--r-border);
    background: var(--r-chrome);
    color: var(--r-fg);
  }

  .group,
  .lost {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .sentence,
  .lost,
  .problem {
    flex: 1;
    min-width: 0;
    margin: 0;
  }

  .sentence {
    overflow: hidden;
    font-family: var(--serif);
    font-size: 14px;
    color: var(--r-muted);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .problem {
    padding-left: 8px;
    font-size: 13.5px;
    line-height: 1.4;
  }

  .lost {
    flex-wrap: wrap;
    gap: 6px;
  }

  button {
    border: none;
    background: transparent;
    color: var(--r-fg);
  }

  .icon {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 34px;
    height: 34px;
    padding: 0;
    border-radius: 10px;
  }

  .icon.small {
    width: 28px;
    height: 28px;
  }

  .icon:hover:not(:disabled),
  .icon.on {
    background: var(--r-hover);
  }

  .icon.on {
    color: var(--r-link);
  }

  .play {
    position: relative;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border-radius: 50%;
    background: var(--r-link);
    color: var(--r-bg);
  }

  .play:hover:not(:disabled) {
    background: color-mix(in srgb, var(--r-link) 88%, var(--r-fg));
  }

  /* A turning ring while the voice is being made. */
  .waiting::after {
    content: '';
    position: absolute;
    inset: -4px;
    border: 2px solid var(--r-link);
    border-right-color: transparent;
    border-radius: 50%;
    animation: spin 900ms linear infinite;
  }

  @keyframes spin {
    to {
      rotate: 1turn;
    }
  }

  .speed {
    min-width: 44px;
    font-size: 13px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .text {
    padding: 7px 12px;
    border-radius: 9px;
    background: var(--r-hover);
    color: var(--r-link);
    font-size: 13px;
    font-weight: 600;
  }

  @media (max-width: 720px) {
    .sentence {
      visibility: hidden;
    }
  }
</style>
