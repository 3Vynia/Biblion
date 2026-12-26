<script lang="ts">
  // What one version of Biblion brings, as its changelog says: used in About,
  // when a new version is found, and after updating.
  import { inline, type Release } from '../lib/changelog'
  import { msg, tr } from '../lib/i18n.svelte'

  let { release }: { release: Release } = $props()

  const SECTION_NAMES: Record<string, string> = {
    New: msg('New||changes'),
    Changed: msg('Changed||changes'),
    Library: msg('Library'),
    Reading: msg('Reading'),
    'Read aloud': msg('Read aloud'),
    Discover: msg('Discover'),
    Ambience: msg('Ambience'),
    Stats: msg('Stats'),
    'And also': msg('And also'),
    Better: msg('Better'),
    Fixed: msg('Fixed'),
    Privacy: msg('Privacy'),
    'Good to know': msg('Good to know'),
  }
</script>

<div class="release-notes">
  {#each release.intro as p, i (i)}<p class="intro">{@html inline(p)}</p>{/each}
  {#each release.sections as s (s.title)}
    <h6>{SECTION_NAMES[s.title] ? tr(SECTION_NAMES[s.title]) : s.title}</h6>
    {#each s.text as p, i (i)}<p>{@html inline(p)}</p>{/each}
    {#if s.items.length}
      <ul class="items">
        {#each s.items as item, i (i)}<li>{@html inline(item)}</li>{/each}
      </ul>
    {/if}
  {/each}
</div>

<style>
  h6 {
    margin: 18px 0 8px;
    color: var(--accent);
    font-size: 13px;
    font-weight: 650;
  }

  h6:first-child {
    margin-top: 4px;
  }

  p {
    margin: 0 0 8px;
    font-size: 13.5px;
    line-height: 1.6;
  }

  .intro {
    color: var(--muted);
  }

  .items {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .items li {
    position: relative;
    padding-left: 18px;
    font-size: 13.5px;
    line-height: 1.6;
  }

  .items li::before {
    content: '';
    position: absolute;
    left: 3px;
    top: 0.62em;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--accent) 70%, transparent);
  }

  .release-notes :global(kbd) {
    padding: 1px 6px;
    border: 1px solid var(--border);
    border-bottom-width: 2px;
    border-radius: 5px;
    font-family: inherit;
    font-size: 12px;
  }

  .release-notes :global(code) {
    padding: 1px 5px;
    border-radius: 5px;
    background: var(--surface-2);
    font-size: 12.5px;
  }

  .release-notes :global(a) {
    color: var(--accent);
  }
</style>
