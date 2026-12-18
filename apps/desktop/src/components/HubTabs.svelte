<script lang="ts">
  // The tabs of the menu's groups (Library, My reading, Discover), above the
  // screen. Services that are off wait at the end, a step from being on.
  import { downloads } from '../lib/downloads.svelte'
  import { formatCount } from '../lib/format'
  import { tr } from '../lib/i18n.svelte'
  import { HUBS, hubOf, nav, sectionOf, type Hub, type Section } from '../lib/nav.svelte'
  import { loadServices, openSection, remember, SECTIONS } from '../lib/sections.svelte'
  import { ui } from '../lib/uiSettings.svelte'
  import Icon from './Icon.svelte'

  const section = $derived(sectionOf(nav.route))
  const hub = $derived(hubOf(section))
  const name = (h: Hub) => ({ library: tr('Library'), mine: tr('My reading'), discover: tr('Discover') })[h]
  const isOff = (s: Section) => SECTIONS[s].on?.() === false
  const all = $derived<readonly Section[]>(hub ? HUBS[hub] : [])
  const tabs = $derived(all.filter((s) => !isOff(s) || s === section))
  const off = $derived(all.filter((s) => isOff(s) && s !== section))
  const pinned = $derived(ui.value.pinned.includes(section))

  let strip = $state<HTMLElement>()
  // In narrow windows the tabs scroll: the open one stays in view.
  $effect(() => {
    void section
    strip?.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  })

  $effect(() => {
    if (hub) remember(hub, section)
    if (hub === 'discover') void loadServices()
  })

  function togglePin() {
    ui.update({ pinned: pinned ? ui.value.pinned.filter((s) => s !== section) : [...ui.value.pinned, section] })
  }
</script>

{#if hub}
  <div class="bar">
    <nav bind:this={strip} aria-label={name(hub)}>
      {#each tabs as s (s)}
        {#if s === 'authors'}<span class="by">{tr('View by')}</span>{/if}
        {@const count = SECTIONS[s].count?.()}
        <button class="tab" class:on={s === section} aria-current={s === section ? 'page' : undefined} onclick={() => openSection(s)}>
          <Icon name={SECTIONS[s].icon} size={15} />
          {tr(SECTIONS[s].label)}
          {#if s === 'downloads' && downloads.moving.length}
            <span class="count">{Math.floor(downloads.fraction * 100)}%</span>
          {:else if count}<span class="count">{formatCount(count)}</span>{/if}
        </button>
      {/each}
      {#each off as s (s)}
        <button class="tab off" onclick={() => openSection(s)} title={tr('Turned off. Open it to turn it on.')}>
          <Icon name="plus" size={13} />
          {tr(SECTIONS[s].label)}
        </button>
      {/each}
    </nav>
    <button class="pin" class:on={pinned} aria-pressed={pinned} onclick={togglePin} title={pinned ? tr('Unpin from the menu') : tr('Pin to the menu')} aria-label={tr('Pin “{name}” to the menu', { name: tr(SECTIONS[section].label) })}>
      <Icon name="pin" size={15} filled={pinned} />
    </button>
  </div>
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
    margin: 8px 28px 0;
    border-bottom: 1px solid var(--border);
  }

  nav {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 2px;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .tab {
    position: relative;
    display: inline-flex;
    flex-shrink: 0;
    align-items: center;
    gap: 7px;
    height: 40px;
    padding: 0 11px;
    border: none;
    border-radius: 8px 8px 0 0;
    background: none;
    color: var(--muted);
    font-size: 13.5px;
    white-space: nowrap;
  }

  .tab:hover:not(:disabled) {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    color: var(--text);
  }

  .tab:focus-visible {
    outline-offset: -2px;
  }

  .tab.on {
    color: var(--accent);
    font-weight: 600;
  }

  .tab.on::after {
    content: '';
    position: absolute;
    right: 8px;
    bottom: 0;
    left: 8px;
    height: 2px;
    border-radius: 2px 2px 0 0;
    background: var(--accent);
    animation: grow 260ms var(--ease);
  }

  @keyframes grow {
    from {
      transform: scaleX(0.2);
      opacity: 0;
    }
  }

  .tab.off {
    gap: 4px;
    font-size: 12.5px;
    opacity: 0.75;
  }

  .by {
    flex-shrink: 0;
    margin: 0 4px 0 10px;
    padding-left: 14px;
    border-left: 1px solid var(--border);
    color: var(--muted);
    font-size: 12px;
  }

  .count {
    padding: 0 7px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--text) 7%, transparent);
    color: var(--muted);
    font-size: 11px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    line-height: 18px;
  }

  .on .count {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .pin {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: 8px;
    background: none;
    color: var(--muted);
  }

  .pin.on {
    color: var(--accent);
  }
</style>
