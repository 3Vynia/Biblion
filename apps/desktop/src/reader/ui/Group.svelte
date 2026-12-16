<script lang="ts">
  // A few settings that go together, under a name.
  import type { Snippet } from 'svelte'
  import { tr } from '../../lib/i18n.svelte'

  interface Props {
    title: string
    /** Shown when something in it is not as it came. */
    onreset?: () => void
    children: Snippet
  }

  let { title, onreset, children }: Props = $props()
</script>

<section class="group" aria-label={title}>
  <div class="head">
    <h4>{title}</h4>
    {#if onreset}<button class="reset" onclick={onreset}>{tr('Put back')}</button>{/if}
  </div>
  <div class="body">{@render children()}</div>
</section>

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 14px 16px;
    border: 1px solid color-mix(in srgb, var(--r-border) 80%, transparent);
    border-radius: 14px;
    background: color-mix(in srgb, var(--r-fg) 3%, transparent);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 20px;
  }

  h4 {
    margin: 0;
    font-size: 12px;
    font-weight: 650;
    letter-spacing: 0.02em;
    color: var(--r-muted);
  }

  .reset {
    padding: 0;
    border: none;
    background: none;
    color: var(--r-link);
    font-size: 12px;
    font-weight: 600;
  }

  .reset:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
</style>
