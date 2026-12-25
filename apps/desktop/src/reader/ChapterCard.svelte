<script lang="ts">
  // The next chapter at the end of a book, or the one before when turning back
  // from its first page.
  import { fly } from 'svelte/transition'
  import Icon from '../components/Icon.svelte'
  import { tr } from '../lib/i18n.svelte'
  import { ms } from '../lib/motion'
  import type { Chapters } from './chapters.svelte'

  let { chapters, atEnd }: { chapters: Chapters; atEnd: boolean } = $props()

  const which = $derived(chapters.offered === 'prev' ? 'prev' : atEnd && chapters.following ? 'next' : null)
  const book = $derived(which === 'prev' ? chapters.preceding : which === 'next' ? chapters.following : null)
</script>

{#if which && book}
  <div class="chapter-card {which}" class:offered={chapters.offered === which} transition:fly={{ y: 24, duration: ms(240) }}>
    <span class="label">{which === 'next' ? tr('Next') : tr('Previous')}</span>
    <span class="title">{book.title}</span>
    <button class="primary" onclick={() => chapters.open(which)}>
      {#if which === 'prev'}<Icon name="chevronLeft" size={16} />{/if}
      {which === 'next' ? tr('Continue') : tr('Go back')}
      {#if which === 'next'}<Icon name="chevronRight" size={16} />{/if}
    </button>
  </div>
{/if}

<style>
  .chapter-card {
    position: absolute;
    bottom: clamp(70px, 9vh, 110px);
    z-index: 6;
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 2px 18px;
    max-width: min(440px, calc(100% - 32px));
    padding: 14px 14px 14px 20px;
    border-radius: 14px;
    border: 1px solid var(--r-border);
    background: var(--r-chrome);
    color: var(--r-fg);
    box-shadow: 0 14px 40px rgb(0 0 0 / 0.35);
    transition:
      transform 200ms var(--ease, ease),
      box-shadow 200ms;
  }

  .next {
    right: clamp(16px, 3vw, 40px);
  }

  .prev {
    left: clamp(16px, 3vw, 40px);
  }

  .offered {
    transform: scale(1.04);
    box-shadow:
      0 18px 50px rgb(0 0 0 / 0.45),
      0 0 0 2px var(--accent);
  }

  .label {
    grid-column: 1;
    font-size: 12px;
    color: var(--r-muted);
  }

  .title {
    grid-column: 1;
    font-weight: 600;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  button {
    grid-column: 2;
    grid-row: 1 / 3;
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  @media (prefers-reduced-motion: reduce) {
    .chapter-card {
      transition: none;
    }
  }
</style>
