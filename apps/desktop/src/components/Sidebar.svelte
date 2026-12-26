<script lang="ts">
  import { layout } from '../lib/layout.svelte'
  import { ui } from '../lib/uiSettings.svelte'
  import { tr } from '../lib/i18n.svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import { HUBS, hubOf, nav, sectionOf, type Hub, type Section } from '../lib/nav.svelte'
  import { loadServices, openHub, openSection, remember, sectionMenu, SECTIONS } from '../lib/sections.svelte'
  import { contextMenu } from '../lib/contextMenu.svelte'
  import { library } from '../lib/library.svelte'
  import { formatCount } from '../lib/format'
  import { downloads } from '../lib/downloads.svelte'
  import ProgressRing from './ProgressRing.svelte'
  import { scan } from '../lib/scan.svelte'
  import { updates } from '../lib/updates.svelte'
  import { ambience } from '../lib/ambience/store.svelte'
  import { MODES, sceneName } from '../lib/ambience/settings'

  type Entry = { hub: Hub; label: string; icon: IconName } | { section: Section }

  // While search results are shown, no section is the current one.
  const section = $derived(nav.searching ? null : sectionOf(nav.route))
  const hub = $derived(section && hubOf(section))
  const collapsed = $derived(layout.sidebarCollapsed)
  const unfinished = $derived(downloads.items.some((d) => d.state !== 'done'))
  const inSettings = $derived(section === 'settings' || section === 'health')
  /** A new version was found and is not installed yet. */
  const updateWaits = $derived(updates.step === 'found')

  const entries = $derived<Entry[]>([
    { section: 'home' },
    { hub: 'library', label: tr('Library'), icon: 'books' },
    { hub: 'mine', label: tr('My reading'), icon: 'reading' },
    { hub: 'discover', label: tr('Discover'), icon: 'globe' },
  ])

  // One group open at a time, so the menu stays short. Arriving at a section
  // any way (a shortcut, a link, going back) opens its group.
  let opened = $state<Hub | null>(null)
  $effect(() => {
    if (!section || !hub) return
    opened = hub
    remember(hub, section)
  })
  $effect(() => {
    if (opened === 'discover') void loadServices()
  })

  /** Services that are off stay in their place, a step from being on. */
  const isOff = (s: Section) => SECTIONS[s].on?.() === false

  async function pressHub(e: MouseEvent, h: Hub, label: string) {
    if (collapsed) {
      // Only icons fit: its sections open beside it.
      const box = (e.currentTarget as HTMLElement).getBoundingClientRect()
      if (h === 'discover') await loadServices()
      contextMenu.current = {
        x: box.right + 10,
        y: box.top - 4,
        title: label,
        items: HUBS[h].map((s) => ({ label: tr(SECTIONS[s].label), icon: SECTIONS[s].icon, checked: s === section, run: () => openSection(s) })),
      }
    } else if (hub === h) opened = opened === h ? null : h
    else {
      opened = h
      void openHub(h)
    }
  }

  const scanLabel = $derived(
    scan.phase === 'processing' ? tr('Scanning {fraction}%', { fraction: Math.floor((scan.fraction ?? 0) * 100) }) : tr('Looking for books…'),
  )
</script>

<aside class="sidebar" class:collapsed>
  <div class="brand">
    <span class="logo" aria-hidden="true"><Icon name="reading" size={18} strokeWidth={2} /></span>
    {#if !collapsed}<span class="name">Biblion</span>{/if}
    <button
      class="toggle"
      onclick={() => layout.toggleSidebar()}
      title={collapsed ? tr('Expand sidebar (Ctrl+B)') : tr('Collapse sidebar (Ctrl+B)')}
      aria-label={collapsed ? tr('Show sidebar') : tr('Hide sidebar')}
      aria-expanded={!collapsed}
    >
      <Icon name="panel" size={17} />
    </button>
  </div>

  {#if !ui.value.searchAlways}
    <button
      class="item find"
      onclick={() => layout.callSearch()}
      aria-label={collapsed ? tr('Search the whole library') : undefined}
      title={collapsed ? tr('Search the whole library') : undefined}
    >
      <Icon name="search" size={18} />
      {#if !collapsed}<span class="label">{tr('Search')}</span><kbd>Ctrl K</kbd>{/if}
    </button>
  {/if}

  {#snippet row(id: Section)}
    {@const info = SECTIONS[id]}
    {@const count = info.count?.()}
    <button
      class="item"
      class:active={section === id}
      aria-current={section === id ? 'page' : undefined}
      aria-label={collapsed ? tr(info.label) : undefined}
      title={collapsed ? tr(info.label) : undefined}
      onclick={() => openSection(id)}
      oncontextmenu={hubOf(id) ? (e) => sectionMenu(e, id) : undefined}
    >
      <Icon name={info.icon} size={18} />
      {#if !collapsed}
        <span class="label">{tr(info.label)}</span>
        {#if count}<span class="count">{formatCount(count)}</span>{/if}
      {/if}
    </button>
  {/snippet}

  <nav aria-label={tr('Sections')}>
    {#each entries as entry ('hub' in entry ? entry.hub : entry.section)}
      {#if 'section' in entry}
        {@render row(entry.section)}
      {:else}
        {@const h = entry.hub}
        {@const open = opened === h && !collapsed}
        {@const list = HUBS[h] as readonly Section[]}
        {@const at = hub === h ? list.indexOf(section!) : -1}
        <div class="hub" class:open>
          <button
            class="item"
            class:inside={hub === h}
            class:active={hub === h && !open}
            aria-expanded={collapsed ? undefined : open}
            aria-haspopup={collapsed ? 'menu' : undefined}
            aria-label={collapsed ? entry.label : undefined}
            title={collapsed ? entry.label : undefined}
            onclick={(e) => pressHub(e, h, entry.label)}
          >
            <Icon name={entry.icon} size={18} />
            {#if !collapsed}
              <span class="label">{entry.label}</span>
              <span class="chevron"><Icon name="chevronDown" size={15} /></span>
            {/if}
          </button>
          {#if !collapsed}
            <div class="fold" inert={!open}>
              <div class="branches" role="group" aria-label={entry.label} style:--at={at}>
                {#if at >= 0}
                  <span class="card" aria-hidden="true"></span>
                  <span class="trail" aria-hidden="true"></span>
                {/if}
                {#each list as s, i (s)}
                  {@const count = SECTIONS[s].count?.()}
                  {@const off = isOff(s) && s !== section}
                  <button
                    class="leaf"
                    class:active={s === section}
                    class:off
                    style:--i={i}
                    aria-current={s === section ? 'page' : undefined}
                    title={off ? tr('Turned off. Open it to turn it on.') : undefined}
                    onclick={() => openSection(s)}
                    oncontextmenu={(e) => sectionMenu(e, s)}
                  >
                    <span class="label">{tr(SECTIONS[s].label)}</span>
                    {#if off}<Icon name="plus" size={13} />
                    {:else if count}<span class="count" class:live={s === 'reading'}>{formatCount(count)}</span>{/if}
                  </button>
                {/each}
              </div>
            </div>
          {/if}
        </div>
      {/if}
    {/each}
    {#if ui.value.pinned.length}
      {#if collapsed}<hr />{:else}<h2>{tr('Pinned')}</h2>{/if}
      {#each ui.value.pinned as id (id)}{@render row(id)}{/each}
    {/if}
  </nav>

  <div class="footer">
    {#if ambience.playing}
      <div class="player" class:collapsed>
        <button class="item now-playing" onclick={() => nav.jump({ name: 'settings', panel: 'ambience' })} title={tr('Ambience settings')}>
          <span class="bars" aria-hidden="true"><i></i><i></i><i></i></span>
          {#if !collapsed}
            <span class="label">
              {(ambience.active && sceneName(ambience.active)) ??
                (ambience.value.soundscape.on ? tr(MODES.find((m) => m.id === ambience.value.soundscape.mode)?.label ?? '') : tr('Ambience'))}
            </span>
          {/if}
        </button>
        {#if !collapsed}
          <button class="pause" onclick={() => ambience.pause()} aria-label={tr('Pause ambience')} title={tr('Pause')}><Icon name="pause" size={14} filled /></button>
        {/if}
      </div>
    {/if}
    <button
      class="item"
      class:active={section === 'downloads'}
      aria-current={section === 'downloads' ? 'page' : undefined}
      aria-label={collapsed ? tr('Downloads') : undefined}
      title={collapsed ? tr('Downloads') : undefined}
      onclick={() => openSection('downloads')}
    >
      {#if downloads.moving.length}<ProgressRing value={downloads.fraction} size={18} stroke={2.5} label={false} />{:else}<Icon name="save" size={18} />{/if}
      {#if !collapsed}
        <span class="label">{tr('Downloads')}</span>
        {#if downloads.moving.length}<span class="count live">{Math.floor(downloads.fraction * 100)}%</span>{:else if unfinished}<span class="count live">{formatCount(downloads.items.filter((d) => d.state !== 'done').length)}</span>{/if}
      {/if}
    </button>
    {#if scan.running}
      <button class="item scanning" onclick={() => nav.jump({ name: 'settings', panel: 'library' })} title={scanLabel}>
        <span class="spinner" aria-hidden="true"></span>
        {#if !collapsed}<span class="label">{scanLabel}</span>{/if}
      </button>
    {/if}
    <button
      class="item"
      class:active={inSettings}
      aria-current={inSettings ? 'page' : undefined}
      aria-label={collapsed ? tr('Settings') : undefined}
      title={updateWaits ? tr('Biblion {version} is out', { version: updates.found?.version ?? '' }) : collapsed ? tr('Settings') : undefined}
      onclick={() => nav.jump(updateWaits ? { name: 'settings', panel: 'about' } : { name: 'settings' })}
    >
      <span class="icon-wrap"><Icon name="settings" size={18} />{#if updateWaits}<span class="update-dot" aria-hidden="true"></span>{/if}</span>
      {#if !collapsed}<span class="label">{tr('Settings')}</span>{/if}
      {#if updateWaits && !collapsed}<span class="count live">{tr('New version')}</span>{/if}
    </button>
  </div>
</aside>

<style>
  .sidebar {
    /* A card above the menu: lighter than it, in light and in dark. */
    --raised: color-mix(in srgb, var(--surface) 92%, white);
    display: flex;
    flex-direction: column;
    width: 244px;
    height: 100%;
    padding: 14px 10px 12px;
    background: var(--sidebar);
    border-right: 1px solid var(--border);
    overflow-x: hidden;
    overflow-y: auto;
    transition: width 280ms var(--ease);
  }

  .sidebar.collapsed {
    width: 68px;
  }

  /* Brand row: logo, name and the collapse toggle. */
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    margin-bottom: 18px;
    padding-left: 6px;
  }

  .collapsed .brand {
    flex-direction: column;
    height: auto;
    gap: 10px;
    padding: 0;
  }

  .logo {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    color: var(--accent-text);
    background: linear-gradient(140deg, var(--accent), color-mix(in srgb, var(--accent) 60%, #5a2d0c));
    box-shadow: 0 3px 10px color-mix(in srgb, var(--accent) 40%, transparent);
  }

  .name {
    flex: 1;
    font-family: var(--serif);
    font-size: 20px;
    font-weight: 600;
    white-space: nowrap;
  }

  .toggle {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: var(--muted);
  }

  .toggle:hover:not(:disabled) {
    background: color-mix(in srgb, var(--text) 7%, transparent);
    color: var(--text);
  }

  .toggle:focus-visible {
    outline-offset: 0;
  }

  nav {
    flex: 1;
  }

  /* A group unfolds its sections on branches that grow from its icon. */
  .chevron {
    display: grid;
    transition: transform 320ms var(--ease);
  }

  .open .chevron {
    transform: rotate(180deg);
  }

  .fold {
    display: grid;
    grid-template-rows: 0fr;
    transition: grid-template-rows 340ms var(--ease);
  }

  .open .fold {
    grid-template-rows: 1fr;
  }

  .branches {
    --row: 36px;
    --gap: 4px;
    --line: color-mix(in srgb, var(--text) 16%, var(--sidebar));
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    min-height: 0;
    overflow: hidden;
    margin-left: 19px;
    padding: 0 2px 0 17px;
  }

  .open .branches {
    margin-bottom: 8px;
  }

  .leaf {
    position: relative;
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: var(--row);
    padding: 0 10px 0 12px;
    border: none;
    border-radius: 10px;
    background: none;
    color: var(--muted);
    font-size: 13.5px;
    text-align: left;
    opacity: 0;
    transform: translateX(-8px);
    transition:
      opacity 220ms ease,
      transform 300ms var(--ease),
      color 160ms ease;
  }

  .open .leaf {
    opacity: 1;
    transform: none;
    /* One after another, as the branch reaches them. */
    transition-delay: calc(var(--i) * 32ms), calc(var(--i) * 32ms), 0ms;
  }

  .open .leaf.off {
    opacity: 0.7;
  }

  .leaf::before,
  .trail {
    content: '';
    position: absolute;
    box-sizing: border-box;
    width: 15px;
    border: solid var(--line);
    border-width: 0 0 1.5px 1.5px;
    border-bottom-left-radius: 10px;
    pointer-events: none;
  }

  .leaf::before {
    bottom: 50%;
    left: -17px;
    height: calc(var(--row) + var(--gap) + 10px);
  }

  .leaf:hover:not(:disabled) {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    color: var(--text);
  }

  .leaf.active,
  .leaf.active:hover:not(:disabled) {
    background: none;
    color: var(--text);
    font-weight: 600;
  }

  .leaf:focus-visible,
  .item:focus-visible {
    outline-offset: -2px;
  }

  /* The way from the group to where you are. */
  .trail {
    top: -10px;
    left: 0;
    z-index: 1;
    height: calc(var(--at) * (var(--row) + var(--gap)) + var(--row) / 2 + 10.75px);
    border-color: var(--accent);
    transition: height 360ms var(--ease);
  }

  .card {
    position: absolute;
    top: 0;
    right: 2px;
    left: 17px;
    height: var(--row);
    border-radius: 10px;
    background: var(--raised);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--text) 6%, transparent),
      0 2px 6px rgb(0 0 0 / 0.1);
    transform: translateY(calc(var(--at) * (var(--row) + var(--gap))));
    transition: transform 360ms var(--ease);
  }

  h2 {
    margin: 18px 10px 6px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--muted);
    white-space: nowrap;
  }

  hr {
    margin: 12px 10px;
    border: none;
    border-top: 1px solid var(--border);
  }

  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 40px;
    padding: 0 10px;
    margin-bottom: 6px;
    border: none;
    border-radius: 10px;
    background: transparent;
    color: var(--muted);
    text-align: left;
    transition:
      background 200ms ease,
      color 200ms ease;
  }

  /* The library search, when its bar is hidden: a quiet field-like row. */
  .find {
    width: auto;
    margin: 0 10px 8px;
    border: 1px solid var(--border);
    background: var(--surface);
  }

  .find .label {
    flex: 1;
  }

  .find kbd {
    padding: 1px 6px;
    border: 1px solid var(--border);
    border-radius: 5px;
    font-family: inherit;
    font-size: 10.5px;
  }

  /* Collapsed: square, centred icons. */
  .collapsed .item {
    justify-content: center;
    padding: 0;
  }

  .item:hover:not(:disabled) {
    background: color-mix(in srgb, var(--text) 6%, transparent);
    color: var(--text);
  }

  .item.inside {
    color: var(--text);
    font-weight: 600;
  }

  .item.active,
  .item.active:hover:not(:disabled) {
    background: var(--raised);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--text) 6%, transparent),
      0 2px 6px rgb(0 0 0 / 0.1);
    color: var(--text);
    font-weight: 600;
  }

  .item:is(.inside, .active) > :global(svg:first-child) {
    color: var(--accent);
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .icon-wrap {
    position: relative;
    display: inline-grid;
  }

  .update-dot {
    position: absolute;
    top: -2px;
    right: -3px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 2px var(--sidebar-bg, var(--surface));
  }

  .count {
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  /* What is going on now stands out; the rest are quiet numbers. */
  .count.live {
    padding: 2px 8px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    color: var(--text);
    font-weight: 600;
  }

  .footer {
    padding-top: 10px;
    margin-top: 10px;
    border-top: 1px solid var(--border);
  }

  .player {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .now-playing {
    color: var(--accent);
    font-size: 13px;
  }

  .pause {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--muted);
  }

  .pause:hover:not(:disabled) {
    background: color-mix(in srgb, var(--text) 7%, transparent);
    color: var(--text);
  }

  /* Three bars dancing slowly: the ambience is on. */
  .bars {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    width: 16px;
    height: 14px;
    flex-shrink: 0;
  }

  .bars i {
    flex: 1;
    border-radius: 1px;
    background: currentColor;
    animation: bar 1.6s ease-in-out infinite;
  }

  .bars i:nth-child(2) {
    animation-delay: -0.5s;
  }

  .bars i:nth-child(3) {
    animation-delay: -1s;
  }

  @keyframes bar {
    0%,
    100% {
      height: 30%;
    }
    50% {
      height: 100%;
    }
  }

  .scanning {
    color: var(--accent);
    font-size: 13px;
  }

  .spinner {
    flex-shrink: 0;
    width: 16px;
    height: 16px;
    border: 2px solid color-mix(in srgb, var(--accent) 25%, transparent);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
