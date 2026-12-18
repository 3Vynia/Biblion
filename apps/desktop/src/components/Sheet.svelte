<script lang="ts">
  // The frame of a window over the library: a title, a body that scrolls and
  // its buttons below. Esc and a click outside close it.
  import { onMount, type Snippet } from 'svelte'
  import { contextMenu } from '../lib/contextMenu.svelte'
  import { dialog } from '../lib/dialog.svelte'
  import { tr } from '../lib/i18n.svelte'
  import { rise } from '../lib/motion'
  import Icon, { type IconName } from './Icon.svelte'

  interface Props {
    icon: IconName
    title: string
    subtitle: string
    onclose: () => void
    children: Snippet
    footer: Snippet
  }

  let { icon, title, subtitle, onclose, children, footer }: Props = $props()
  let box: HTMLDivElement
  const uid = $props.id()

  function onKey(e: KeyboardEvent) {
    if (dialog.current || contextMenu.current) return
    if (e.key === 'Escape') {
      e.preventDefault()
      onclose()
    } else if (e.key === 'Tab') {
      const items = [...box.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), textarea')]
      const i = items.indexOf(document.activeElement as HTMLElement)
      const last = items.length - 1
      if (e.shiftKey ? i <= 0 : i === last) {
        e.preventDefault()
        items[e.shiftKey ? last : 0]?.focus()
      }
    }
    e.stopPropagation()
  }

  onMount(() => box.focus())
</script>

<div class="backdrop" role="presentation" onclick={onclose}></div>
<div class="sheet" role="dialog" aria-modal="true" aria-labelledby={uid} tabindex="-1" bind:this={box} onkeydown={onKey} in:rise={{ y: 16, scale: 0.98, duration: 240 }}>
  <header>
    <span class="badge"><Icon name={icon} size={18} /></span>
    <div>
      <h2 id={uid}>{title}</h2>
      <p>{subtitle}</p>
    </div>
    <button class="ghost close" onclick={onclose} aria-label={tr('Close')}><Icon name="close" size={17} /></button>
  </header>
  <div class="body">{@render children()}</div>
  <footer>{@render footer()}</footer>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 30;
    background: rgb(0 0 0 / 0.45);
    animation: fade 200ms ease both;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  .sheet {
    position: fixed;
    top: 50%;
    left: 50%;
    z-index: 31;
    display: flex;
    flex-direction: column;
    width: min(640px, calc(100vw - 32px));
    max-height: calc(100vh - 48px);
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 18px;
    outline: none;
    background: var(--surface);
    box-shadow: 0 30px 80px rgb(0 0 0 / 0.45);
    translate: -50% -50%;
  }

  header {
    display: flex;
    align-items: center;
    gap: 13px;
    padding: 18px 20px 14px;
    border-bottom: 1px solid var(--border);
  }

  .badge {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent);
  }

  h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 20px;
  }

  p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: 12.5px;
  }

  .close {
    align-self: flex-start;
    margin-left: auto;
    padding: 6px;
    border-radius: 50%;
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 0;
    overflow-y: auto;
    padding: 18px 20px;
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 12px 20px;
    border-top: 1px solid var(--border);
  }
</style>
