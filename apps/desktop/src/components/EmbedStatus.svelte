<script lang="ts">
  // Progress and outcome of writing details into files.
  import { tr } from '../lib/i18n.svelte'
  import { embedding } from '../lib/embed.svelte'
  import { rise } from '../lib/motion'
  import Icon from './Icon.svelte'

  const run = $derived(embedding.running)
</script>

{#if run || embedding.result}
  <div class="status" role="status" in:rise={{ y: 12, duration: 260 }}>
    {#if run}
      <div class="text">
        <span>{run.total > 1 ? tr('Writing details: {n} of {total}', { n: Math.min(run.done + 1, run.total), total: run.total }) : tr('Writing details…')}</span>
        <div class="bar" class:unknown={run.total === 1}><div style:width="{run.total === 1 ? 35 : (run.done / run.total) * 100}%"></div></div>
      </div>
      <button class="ghost" disabled={run.stopping} onclick={() => embedding.stop()}>{tr('Cancel')}</button>
    {:else}
      <div class="text">
        <span>{embedding.result}</span>
        {#each embedding.failed.slice(0, 5) as f (f)}<small>{f}</small>{/each}
      </div>
      <button class="ghost" onclick={() => embedding.dismiss()} aria-label={tr('Dismiss')}><Icon name="close" size={14} /></button>
    {/if}
  </div>
{/if}

<style>
  .status {
    position: fixed;
    left: 50%;
    bottom: 24px;
    translate: -50% 0;
    z-index: 25;
    display: flex;
    align-items: center;
    gap: 14px;
    width: max-content;
    max-width: min(560px, calc(100vw - 32px));
    padding: 12px 12px 12px 18px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
    box-shadow: var(--shadow-lift);
    font-size: 14px;
  }

  .text {
    flex: 1;
    display: grid;
    gap: 6px;
    min-width: 220px;
  }

  small {
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  .bar {
    height: 5px;
    border-radius: 3px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .bar div {
    height: 100%;
    border-radius: 3px;
    background: var(--accent);
    transition: width 300ms ease;
  }

  .unknown div {
    animation: slide 1.4s ease-in-out infinite alternate;
  }

  @keyframes slide {
    to {
      translate: 186% 0;
    }
  }
</style>
