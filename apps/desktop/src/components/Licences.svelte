<script lang="ts">
  // The third-party software inside Biblion and its licences. The list is
  // generated (pnpm licences) and only loaded when this window opens.
  import { tr } from '../lib/i18n.svelte'
  import { onMount } from 'svelte'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { fade, scale } from 'svelte/transition'
  import Icon from './Icon.svelte'
  import { ms } from '../lib/motion'
  import data from '../licences.json'

  let { onclose }: { onclose: () => void } = $props()

  let query = $state('')
  let openName = $state<string | null>(null)
  let sheet: HTMLDivElement
  let field: HTMLInputElement

  const found = $derived.by(() => {
    const q = query.trim().toLowerCase()
    return q ? data.packages.filter((p) => `${p.name} ${p.licence}`.toLowerCase().includes(q)) : data.packages
  })

  // Keys stay in the window: the library's shortcuts must not fire behind it.
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose()
    else if (e.key === 'Tab') {
      const items = [...sheet.querySelectorAll<HTMLElement>('button, input')]
      const edge = e.shiftKey ? items[0] : items.at(-1)
      if (document.activeElement === edge) {
        e.preventDefault()
        ;(e.shiftKey ? items.at(-1) : items[0])?.focus()
      }
    }
    e.stopPropagation()
  }

  function portal(node: HTMLElement) {
    document.body.appendChild(node)
    return { destroy: () => node.remove() }
  }

  onMount(() => {
    const before = document.activeElement as HTMLElement | null
    field.focus()
    return () => before?.focus()
  })
</script>

<div use:portal>
  <div class="backdrop" role="presentation" onclick={onclose} transition:fade={{ duration: ms(150) }}></div>
  <div
    class="sheet"
    role="dialog"
    aria-modal="true"
    aria-labelledby="licences-title"
    tabindex="-1"
    bind:this={sheet}
    onkeydown={onKey}
    transition:scale={{ start: 0.97, duration: ms(180) }}
  >
    <header>
      <div>
        <h2 id="licences-title">{tr('Licences')}</h2>
        <p>{tr('Biblion is built with the work of many people. Thank you.')}</p>
      </div>
      <button class="ghost close" onclick={onclose} aria-label={tr('Close')}><Icon name="close" size={16} /></button>
    </header>
    <input class="find" type="search" bind:this={field} bind:value={query} placeholder={tr('Find a package or licence')} aria-label={tr('Find a package or licence')} />
    <div class="list">
      {#each found as p (p.name + p.version)}
        {@const id = p.name + p.version}
        <button class="package" aria-expanded={openName === id} onclick={() => (openName = openName === id ? null : id)}>
          <span class="name">{p.name} <small>{p.version}</small></span>
          <span class="licence">{p.licence}</span>
        </button>
        {#if openName === id}
          <div class="texts">
            {#if p.url}<button class="link" onclick={() => openUrl(p.url!)}>{p.url}</button>{/if}
            {#each p.texts as t (t)}<pre>{data.texts[t]}</pre>{/each}
          </div>
        {/if}
      {:else}
        <p class="none">{tr('Nothing matches “{query}”.', { query: query.trim() })}</p>
      {/each}
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 30;
    background: rgb(0 0 0 / 0.45);
    backdrop-filter: blur(3px);
  }

  .sheet {
    position: fixed;
    z-index: 31;
    inset: 0;
    margin: auto;
    display: flex;
    flex-direction: column;
    width: min(720px, calc(100vw - 32px));
    height: min(680px, calc(100vh - 48px));
    border-radius: 18px;
    border: 1px solid var(--border);
    background: var(--surface);
    box-shadow: 0 30px 80px rgb(0 0 0 / 0.4);
    overflow: hidden;
    outline: none;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 20px 22px 12px;
  }

  h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 21px;
  }

  header p {
    margin: 3px 0 0;
    font-size: 12.5px;
    color: var(--muted);
  }

  .close {
    padding: 6px;
    border-radius: 50%;
  }

  .find {
    margin: 0 22px 12px;
    padding: 8px 12px;
    border-radius: 10px;
    color: var(--text);
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 12px 16px;
    border-top: 1px solid var(--border);
  }

  .package {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    width: 100%;
    padding: 9px 10px;
    border: none;
    border-radius: 8px;
    background: transparent;
    text-align: left;
    /* Hundreds of rows: only those on screen are laid out. */
    content-visibility: auto;
    contain-intrinsic-size: auto 36px;
  }

  .package[aria-expanded='true'] {
    color: var(--accent);
    background: var(--accent-soft);
  }

  .name {
    font-weight: 500;
  }

  small,
  .licence {
    color: var(--muted);
    font-weight: 400;
    font-size: 12px;
  }

  .licence {
    text-align: right;
  }

  .texts {
    padding: 8px 10px 14px;
  }

  pre {
    margin: 8px 0 0;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--bg);
    font-size: 11.5px;
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font-size: 12.5px;
    text-decoration: underline;
  }

  .none {
    padding: 24px 10px;
    color: var(--muted);
    text-align: center;
  }
</style>
