<script lang="ts">
  // Before a service's first download: where should what it brings go?
  // Biblion suggests a folder; the user takes it or picks another.
  import { open } from '@tauri-apps/plugin-dialog'
  import Icon from './Icon.svelte'
  import { errorMessage } from '../lib/api'
  import { folders, SERVICES } from '../lib/folders.svelte'
  import { tr } from '../lib/i18n.svelte'
  import { rise } from '../lib/motion'

  let busy = $state(false)
  let error = $state<string | null>(null)
  let useButton = $state<HTMLButtonElement>()

  const info = $derived(folders.asking)
  const service = $derived(info && SERVICES[info.service])

  $effect(() => {
    if (!info) return
    error = null
    queueMicrotask(() => useButton?.focus())
  })

  async function take(path: string) {
    busy = true
    error = null
    try {
      await folders.answer(path)
    } catch (e) {
      error = errorMessage(e)
    } finally {
      busy = false
    }
  }

  async function another() {
    const picked = await open({ directory: true, multiple: false, title: tr('Where should {service} go?', { service: tr(service!.name) }) })
    if (typeof picked === 'string') await take(picked)
  }

  function onKey(e: KeyboardEvent) {
    if (info && e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      void folders.answer(null)
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

{#if info && service}
  <div class="backdrop" role="presentation" onclick={() => folders.answer(null)}></div>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="folder-title" in:rise={{ y: 12, scale: 0.97, duration: 240 }}>
    <div class="icon"><Icon name={service.icon} size={22} /></div>
    <h2 id="folder-title">{tr('Where should {service} go?', { service: tr(service.name) })}</h2>
    <p>{tr('Each service keeps what it brings in a folder of its own, and Biblion names everything inside. You can change it later in Settings → Library.')}</p>

    <div class="pick">
      <span class="tag">{tr('Suggested')}</span>
      <span class="path" title={info.suggested}><Icon name="folder" size={16} /> {info.suggested}</span>
      <span class="layout">{tr(service.layout)}</span>
    </div>

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      <button class="ghost" onclick={() => folders.answer(null)}>{tr('Cancel')}</button>
      <span class="space"></span>
      <button onclick={another} disabled={busy}>{tr('Choose another…')}</button>
      <button class="primary" bind:this={useButton} onclick={() => take(info.suggested)} disabled={busy}>{tr('Use this folder')}</button>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: rgb(0 0 0 / 0.35);
    backdrop-filter: blur(2px);
    animation: fade 180ms ease both;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  .dialog {
    position: fixed;
    z-index: 41;
    top: 50%;
    left: 50%;
    translate: -50% -50%;
    width: min(500px, calc(100vw - 32px));
    padding: 26px;
    border-radius: 18px;
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: 0 24px 60px rgb(0 0 0 / 0.35);
  }

  .icon {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 14px;
    color: var(--accent);
    background: var(--accent-soft);
  }

  h2 {
    margin: 16px 0 6px;
    font-family: var(--serif);
    font-size: 21px;
  }

  p {
    margin: 0;
    color: var(--muted);
    line-height: 1.5;
  }

  /* The suggested folder, like a label on a drawer. */
  .pick {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 18px;
    padding: 14px 16px;
    border: 1px solid color-mix(in srgb, var(--accent) 45%, var(--border));
    border-radius: 14px;
    background: color-mix(in srgb, var(--accent) 7%, var(--surface));
  }

  .tag {
    align-self: flex-start;
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-text);
    font-size: 11px;
    font-weight: 600;
  }

  .path {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .path :global(svg) {
    flex: none;
    color: var(--accent);
  }

  .layout {
    color: var(--muted);
    font-size: 12.5px;
  }

  .error {
    margin-top: 12px;
    color: var(--danger);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 22px;
  }

  .space {
    flex: 1;
  }
</style>
