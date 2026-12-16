<script lang="ts" generics="T extends string">
  // One choice of a few, in the reader's colours.
  import Icon, { type IconName } from '../components/Icon.svelte'
  import { tr } from '../lib/i18n.svelte'

  interface Props {
    label: string
    value: T
    options: readonly (readonly [T, string, IconName?])[]
    /** Long names: side by side when there is room, stacked otherwise. */
    wrap?: boolean
    /** The name is said around it already. */
    hideLabel?: boolean
    onpick: (value: T) => void
  }

  let { label, value, options, wrap = false, hideLabel = false, onpick }: Props = $props()
</script>

{#if !hideLabel}<span class="label">{label}</span>{/if}
<div class="segmented" class:wrap role="group" aria-label={label}>
  {#each options as [id, name, icon] (id)}
    <button class:on={value === id} aria-pressed={value === id} onclick={() => onpick(id)}>{#if icon}<Icon name={icon} size={15} />{/if} {tr(name)}</button>
  {/each}
</div>

<style>
  .label {
    margin-top: 8px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--r-muted);
  }

  .segmented {
    display: flex;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    background: color-mix(in srgb, var(--r-fg) 8%, transparent);
  }

  button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    min-width: 0;
    padding: 7px 4px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: color-mix(in srgb, var(--r-fg) 72%, transparent);
    font-size: 12.5px;
  }

  button:hover:not(:disabled, .on) {
    background: var(--r-hover, transparent);
    color: var(--r-fg);
  }

  button.on {
    background: color-mix(in srgb, var(--r-link) 13%, var(--r-bg));
    color: var(--r-link);
    font-weight: 600;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.18);
  }

  .wrap {
    flex-wrap: wrap;
  }

  .wrap button {
    flex-basis: 200px;
  }
</style>
