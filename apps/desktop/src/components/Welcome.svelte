<script lang="ts">
  // The first start: where Biblion makes its own folder. Everything it
  // downloads and keeps goes there; the user's own folders stay where they
  // are and are only read.
  import { open } from '@tauri-apps/plugin-dialog'
  import { onMount } from 'svelte'
  import { api, backendText, errorMessage } from '../lib/api'
  import { msg, tr } from '../lib/i18n.svelte'
  import { rise } from '../lib/motion'
  import type { BiblionFolder } from '../lib/types'
  import Icon from './Icon.svelte'

  let info = $state<BiblionFolder | null>(null)
  let path = $state('')
  let busy = $state(false)
  let error = $state<string | null>(null)

  onMount(async () => {
    try {
      info = await api.biblionFolder()
      path = info.suggested
    } catch {
      info = null
    }
  })

  const show = $derived(!!info && !info.folder)
  const sep = $derived(path.includes('\\') ? '\\' : '/')

  async function another() {
    const picked = await open({ directory: true, multiple: false, title: tr('Where should the Biblion folder be?') })
    if (typeof picked === 'string') path = /[\\/]biblion$/i.test(picked) ? picked : `${picked}${sep}Biblion`
  }

  async function create() {
    busy = true
    error = null
    try {
      // Biblion starts again with everything in its new place.
      await api.chooseBiblionFolder(path)
    } catch (e) {
      error = errorMessage(e)
      busy = false
    }
  }

  const PARTS = [
    { name: 'Books', icon: 'books', says: msg('Free books and what you take from catalogs') },
    { name: 'Audiobooks', icon: 'headphones', says: msg('LibriVox audiobooks') },
    { name: 'Manga', icon: 'panels', says: msg('One folder for each series, one file for each chapter') },
    { name: 'Data', icon: 'layers', says: msg('Your library, notes, settings, covers, voices and dictionaries') },
  ] as const
</script>

{#if show && info}
  <div class="welcome" role="dialog" aria-modal="true" aria-labelledby="welcome-title">
    <div class="sheet" in:rise={{ y: 14, duration: 360 }}>
      <div class="mark"><Icon name="books" size={30} strokeWidth={1.6} /></div>
      <h1 id="welcome-title">{tr('Welcome to Biblion')}</h1>
      <p class="lead">{tr('Biblion keeps what it downloads and its own files in one folder, so you always know where everything is. Your own folders of books stay where they are: you add them in Settings, and Biblion only reads them.')}</p>

      <div class="where">
        <span class="label">{tr('The Biblion folder')}</span>
        <div class="path">
          <Icon name="folder" size={18} />
          <code title={path}><bdi>{path}</bdi></code>
          <button class="ghost" onclick={another} disabled={busy}>{tr('Choose another…')}</button>
        </div>
      </div>

      <ul class="tree" aria-label={tr('What goes inside')}>
        {#each PARTS as p, i (p.name)}
          <li style:--i={i}>
            <span class="branch"></span>
            <span class="icon"><Icon name={p.icon} size={16} /></span>
            <span class="words"><strong>{p.name}</strong><small>{tr(p.says)}</small></span>
          </li>
        {/each}
      </ul>

      {#if info.trouble}<p class="error" role="alert">{backendText(info.trouble)}</p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}

      <div class="go">
        <p class="hint">{tr('Your library, reading progress and notes move into Data; nothing in your own folders is touched. You can change every place later in Settings.')}</p>
        <button class="primary big" onclick={create} disabled={busy || !path.trim()}>
          {#if busy}<span class="spinner"></span> {tr('Setting up…')}{:else}{tr('Create the Biblion folder')}{/if}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .welcome {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: grid;
    place-items: center;
    overflow-y: auto;
    padding: 24px;
    background:
      radial-gradient(80% 60% at 20% 0%, color-mix(in srgb, var(--accent) 18%, transparent), transparent 60%),
      radial-gradient(60% 50% at 100% 100%, color-mix(in srgb, var(--accent) 10%, transparent), transparent 60%),
      var(--bg);
  }

  .sheet {
    display: flex;
    flex-direction: column;
    gap: 16px;
    width: min(620px, 100%);
  }

  .mark {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    border-radius: 20px;
    color: var(--accent-text);
    background: linear-gradient(145deg, color-mix(in srgb, var(--accent) 75%, white), var(--accent));
    box-shadow: 0 14px 30px -12px var(--accent);
  }

  h1 {
    margin: 4px 0 0;
    font-family: var(--serif);
    font-size: 38px;
    line-height: 1.1;
  }

  .lead {
    margin: 0;
    max-width: 60ch;
    color: var(--muted);
    font-size: 15px;
    line-height: 1.6;
  }

  .where {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .label {
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
  }

  .path {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 10px 10px 14px;
    border: 1px solid color-mix(in srgb, var(--accent) 45%, var(--border));
    border-radius: 14px;
    background: var(--surface);
    color: var(--accent);
  }

  code {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--text);
    font-size: 14px;
    white-space: nowrap;
    text-overflow: ellipsis;
    direction: rtl;
    text-align: left;
  }

  code bdi {
    direction: ltr;
    unicode-bidi: isolate;
  }

  /* The folder as it will be on disk: a small tree that grows in. */
  .tree {
    display: flex;
    flex-direction: column;
    margin: 0 0 0 22px;
    padding: 0;
    list-style: none;
  }

  .tree li {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 0 7px 22px;
    animation: grow 0.5s var(--calm, ease) both;
    animation-delay: calc(var(--i) * 90ms + 150ms);
  }

  .branch {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 14px;
    border-left: 1.5px solid var(--border);
  }

  .branch::after {
    content: '';
    position: absolute;
    top: 50%;
    left: 0;
    width: 14px;
    border-top: 1.5px solid var(--border);
  }

  .tree li:last-child .branch {
    bottom: 50%;
  }

  .icon {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    background: var(--surface-2);
    color: var(--accent);
  }

  .words {
    display: flex;
    flex-direction: column;
  }

  .words small {
    color: var(--muted);
    font-size: 12px;
  }

  @keyframes grow {
    from {
      opacity: 0;
      transform: translateX(-6px);
    }
  }

  .go {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    margin-top: 6px;
  }

  .go .hint {
    flex: 1 1 260px;
    margin: 0;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.5;
  }

  .big {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 11px 20px;
    font-size: 15px;
  }

  .spinner {
    width: 14px;
    height: 14px;
    border: 2px solid color-mix(in srgb, var(--accent-text) 40%, transparent);
    border-top-color: var(--accent-text);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .error {
    margin: 0;
    color: var(--danger);
  }

  @media (prefers-reduced-motion: reduce) {
    .tree li,
    .spinner {
      animation: none;
    }
  }
</style>
