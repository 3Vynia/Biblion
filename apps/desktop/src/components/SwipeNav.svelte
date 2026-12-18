<script lang="ts">
  // Back and forward with two fingers on a touchpad, and with the side
  // buttons of the mouse. An arrow follows the fingers until it lets go.
  import { contextMenu } from '../lib/contextMenu.svelte'
  import { dialog } from '../lib/dialog.svelte'
  import Icon from './Icon.svelte'

  interface Props {
    /** Off while something is open over the library. */
    off: boolean
    canBack: boolean
    canForward: boolean
    onback: () => void
    onforward: () => void
  }

  let { off, canBack, canForward, onback, onforward }: Props = $props()

  /** How far the fingers go before it counts, in pixels. */
  const FAR = 240
  /** A pause this long ends the gesture (fingers glide on after lifting). */
  const REST_MS = 180

  let pulled = $state(0)
  let spent = false
  let vertical = false
  let timer: ReturnType<typeof setTimeout> | undefined

  const blocked = () => off || !!dialog.current || !!contextMenu.current

  /** Whether something under the pointer scrolls sideways itself. */
  function scrollsSideways(target: EventTarget | null) {
    for (let el = target as HTMLElement | null; el && el !== document.body; el = el.parentElement) {
      if (el.scrollWidth > el.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(el).overflowX)) return true
      if (el.matches('input, textarea')) return true
    }
    return false
  }

  function onwheel(e: WheelEvent) {
    if (e.ctrlKey || e.shiftKey || e.deltaMode !== 0) return
    clearTimeout(timer)
    timer = setTimeout(() => ((pulled = 0), (spent = false), (vertical = false)), REST_MS)
    if (spent || vertical) return
    const [dx, dy] = [e.deltaX, e.deltaY]
    if (pulled === 0) {
      if (!dx || Math.abs(dy) > Math.abs(dx)) {
        // It began as a scroll: it stays one until the fingers rest.
        if (dy) vertical = true
        return
      }
      if (blocked() || scrollsSideways(e.target)) {
        spent = true
        return
      }
    }
    const next = pulled + dx
    if (next < 0 ? !canBack : !canForward) return
    pulled = next
    if (Math.abs(pulled) < FAR) return
    const back = pulled < 0
    spent = true
    pulled = 0
    if (back) onback()
    else onforward()
  }

  function onmouseup(e: MouseEvent) {
    if (e.button !== 3 && e.button !== 4) return
    // The web view would go through its own history, which is empty.
    e.preventDefault()
    if (blocked()) return
    if (e.button === 3 && canBack) onback()
    else if (e.button === 4 && canForward) onforward()
  }
</script>

<svelte:window onwheelcapture={onwheel} {onmouseup} />

{#if pulled}
  {@const part = Math.min(1, Math.abs(pulled) / FAR)}
  <div class="arrow" class:right={pulled > 0} style:opacity={part} style:--pull="{part * 26}px" aria-hidden="true">
    <Icon name={pulled < 0 ? 'chevronLeft' : 'chevronRight'} size={22} />
  </div>
{/if}

<style>
  .arrow {
    position: fixed;
    top: 50%;
    left: 4px;
    z-index: 50;
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border: 1px solid var(--border);
    border-radius: 50%;
    background: var(--surface);
    box-shadow: var(--shadow-lift);
    color: var(--accent);
    pointer-events: none;
    transform: translate(var(--pull), -50%);
  }

  .arrow.right {
    right: 4px;
    left: auto;
    transform: translate(calc(-1 * var(--pull)), -50%);
  }
</style>
