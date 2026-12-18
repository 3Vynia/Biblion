<script lang="ts">
  import { tick } from 'svelte'
  import { contextMenu, type MenuEntry, type MenuItem } from '../lib/contextMenu.svelte'
  import { tr } from '../lib/i18n.svelte'
  import { rise } from '../lib/motion'
  import Icon from './Icon.svelte'

  const menu = $derived(contextMenu.current)
  /** The entries opened from another: one step in, and back. */
  let inner = $state.raw<{ label: string; items: MenuEntry[] } | null>(null)
  let box = $state<HTMLElement>()
  let at = $state({ x: 0, y: 0 })
  let before: HTMLElement | null = null

  async function place() {
    await tick()
    if (!box || !menu) return
    const margin = 8
    at = {
      x: Math.max(margin, Math.min(menu.x, innerWidth - box.offsetWidth - margin)),
      y: Math.max(margin, Math.min(menu.above ? menu.y - box.offsetHeight : menu.y, innerHeight - box.offsetHeight - margin)),
    }
    options()[0]?.focus({ preventScroll: true })
  }

  $effect(() => {
    if (!menu) {
      before?.focus?.({ preventScroll: true })
      before = null
      return
    }
    before ??= document.activeElement as HTMLElement | null
    inner = null
    at = { x: menu.x, y: menu.y }
    void place()
  })

  const options = () => [...(box?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])]

  async function pick(item: MenuItem) {
    if (item.more) {
      const from = menu
      const items = await item.more()
      if (contextMenu.current !== from) return
      inner = { label: item.label, items }
      return place()
    }
    // What the entry opens takes the focus itself.
    before = null
    contextMenu.close()
    item.run?.()
  }

  function back() {
    inner = null
    void place()
  }

  function onKey(e: KeyboardEvent) {
    if (!menu) return
    const list = options()
    const i = list.indexOf(document.activeElement as HTMLButtonElement)
    if (e.key === 'Escape' || e.key === 'Tab') inner && e.key === 'Escape' ? back() : contextMenu.close()
    else if (e.key === 'ArrowDown') list[(i + 1) % list.length]?.focus()
    else if (e.key === 'ArrowUp') list[(i - 1 + list.length) % list.length]?.focus()
    else if (e.key === 'Home') list[0]?.focus()
    else if (e.key === 'End') list.at(-1)?.focus()
    else if (e.key === 'ArrowLeft' && inner) back()
    else if (e.key === 'ArrowRight' && list[i]?.dataset.more !== undefined) list[i].click()
    else if (e.key === 'Enter' || e.key === ' ') {
      e.stopImmediatePropagation()
      return
    }
    e.preventDefault()
    e.stopImmediatePropagation()
  }
</script>

<svelte:window onkeydowncapture={onKey} onresize={() => contextMenu.close()} onblur={() => contextMenu.close()} />

{#if menu}
  <!-- Any press outside closes it; another right click opens the next one. -->
  <div class="catch" role="presentation" onpointerdown={() => contextMenu.close()} oncontextmenu={(e) => e.preventDefault()} onwheel={() => contextMenu.close()}></div>
  {#key menu}
    <div class="menu" role="menu" aria-label={menu.title} tabindex="-1" bind:this={box} style:left="{at.x}px" style:top="{at.y}px" in:rise={{ y: 4, scale: 0.98, duration: 130 }}>
      {#if inner}
        <button class="title back" onclick={back}><Icon name="chevronLeft" size={13} /> {inner.label}</button>
      {:else}
        <p class="title" title={menu.title}>{menu.title}</p>
      {/if}
      <div class="list">
        {#each inner?.items ?? menu.items as item, i (i)}
          {#if !item}
            <hr />
          {:else}
            <button
              class="entry"
              class:danger={item.danger}
              role={item.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
              aria-checked={item.checked}
              aria-haspopup={item.more ? 'menu' : undefined}
              data-more={item.more ? '' : undefined}
              disabled={item.disabled}
              onclick={() => pick(item)}
            >
              <span class="icon">{#if item.checked}<Icon name="check" size={15} strokeWidth={2.4} />{:else if item.icon}<Icon name={item.icon} size={15} />{/if}</span>
              <span class="label">{item.label}</span>
              {#if item.more}<Icon name="chevronRight" size={13} />{/if}
            </button>
          {/if}
        {:else}
          <p class="none">{tr('Nothing here yet.')}</p>
        {/each}
      </div>
    </div>
  {/key}
{/if}

<style>
  .catch {
    position: fixed;
    inset: 0;
    z-index: 600;
  }

  .menu {
    position: fixed;
    z-index: 601;
    display: flex;
    flex-direction: column;
    width: max-content;
    min-width: 210px;
    max-width: min(320px, calc(100vw - 16px));
    max-height: calc(100vh - 16px);
    padding: 5px;
    border: 1px solid var(--border);
    border-radius: 13px;
    outline: none;
    background: var(--surface);
    box-shadow: 0 18px 50px rgb(0 0 0 / 0.4);
  }

  .title {
    overflow: hidden;
    flex-shrink: 0;
    margin: 0;
    padding: 6px 10px 7px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .back {
    display: flex;
    align-items: center;
    gap: 6px;
    border: none;
    border-radius: 8px;
    background: none;
    text-align: left;
  }

  .list {
    overflow-y: auto;
  }

  .entry {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 34px;
    padding: 6px 10px;
    border: none;
    border-radius: 8px;
    background: none;
    color: var(--text);
    font-size: 13.5px;
    text-align: left;
  }

  .entry:hover:not(:disabled),
  .entry:focus-visible,
  .back:hover,
  .back:focus-visible {
    outline: none;
    background: var(--accent-soft);
  }

  .entry.danger {
    color: var(--danger);
  }

  .entry.danger:hover:not(:disabled),
  .entry.danger:focus-visible {
    background: color-mix(in srgb, var(--danger) 14%, transparent);
  }

  .icon {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 16px;
    color: var(--muted);
  }

  .danger .icon {
    color: inherit;
  }

  .label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  hr {
    margin: 5px 10px;
    border: none;
    border-top: 1px solid var(--border);
  }

  .none {
    margin: 0;
    padding: 8px 10px;
    color: var(--muted);
    font-size: 13px;
  }
</style>
