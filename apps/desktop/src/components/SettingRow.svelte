<script lang="ts">
  // One setting: its name and a line of help on the left, the control on the
  // right. Wide rows put the control below, for pickers that need the room.
  import type { Snippet } from 'svelte'

  interface Props {
    label: string
    description?: string
    wide?: boolean
    children?: Snippet
  }

  let { label, description, wide = false, children }: Props = $props()
</script>

<div class="setting" class:wide>
  <div class="text">
    <span class="label">{label}</span>
    {#if description}<span class="description">{description}</span>{/if}
  </div>
  {#if children}<div class="control">{@render children()}</div>{/if}
</div>

<style>
  /* The control drops below its name when the two no longer fit side by side. */
  .setting {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 24px;
    padding: 14px 0;
  }

  .setting.wide {
    flex-direction: column;
    flex-wrap: nowrap;
    align-items: stretch;
    gap: 12px;
  }

  .wide .text {
    flex: none;
  }

  .text {
    flex: 1 1 220px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .label {
    font-weight: 500;
  }

  .description {
    font-size: 12px;
    color: var(--muted);
    line-height: 1.45;
  }

  .control {
    flex-shrink: 0;
    max-width: 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
</style>
