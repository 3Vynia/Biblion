<script lang="ts">
  // What is marked on one page, drawn over it: highlighted lines, areas,
  // bookmarks, and the area being chosen. It lets every click through.
  import Icon from '../components/Icon.svelte'
  import { highlightValue } from '../lib/highlights'
  import type { Rect } from './pageMarks'
  import type { PageMark } from './pageNotes.svelte'

  let { marks, pending }: { marks: PageMark[]; pending: Rect[] } = $props()
</script>

{#snippet box(r: Rect, name: string, color: string | null)}
  <span class={name} style:--c={color} style:left="{r.x * 100}%" style:top="{r.y * 100}%" style:width="{r.w * 100}%" style:height="{r.h * 100}%"></span>
{/snippet}

<div class="marks" aria-hidden="true">
  {#each marks as { annotation: a, rects } (a.id)}
    {#if a.kind === 'bookmark'}
      <span class="ribbon" style:top="{(rects[0]?.y ?? 0) * 100}%"></span>
    {:else}
      {#each rects as r, i (i)}
        {@render box(r, a.text ? 'line' : 'area', highlightValue(a.color))}
      {/each}
      {#if a.note && rects.length}
        <span class="note" style:--c={highlightValue(a.color)} style:left="{(rects[0].x + rects[0].w) * 100}%" style:top="{rects[0].y * 100}%"><Icon name="note" size={11} /></span>
      {/if}
    {/if}
  {/each}
  {#each pending as r, i (i)}
    {@render box(r, 'area pending', null)}
  {/each}
</div>

<style>
  .marks {
    position: absolute;
    inset: 0;
    z-index: 1;
    overflow: clip;
    pointer-events: none;
  }

  span {
    position: absolute;
  }

  .line {
    border-radius: 2px;
    background: color-mix(in srgb, var(--c) 42%, transparent);
  }

  /* Areas are over pictures: an outline, so that they are not covered. */
  .area {
    border: 2px solid var(--c);
    border-radius: 5px;
    background: color-mix(in srgb, var(--c) 14%, transparent);
    box-shadow: 0 0 0 1px rgb(0 0 0 / 0.35);
  }

  .pending {
    --c: var(--r-link);
    border-style: dashed;
  }

  .note {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    translate: -50% -50%;
    border-radius: 50%;
    background: var(--c);
    color: #1f1b16;
    box-shadow: 0 1px 4px rgb(0 0 0 / 0.45);
  }

  .ribbon {
    right: 14px;
    width: 20px;
    height: 34px;
    background: var(--r-link);
    clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 76%, 0 100%);
    animation: drop 300ms var(--ease);
  }

  @keyframes drop {
    from {
      transform: translateY(-100%);
    }
  }
</style>
