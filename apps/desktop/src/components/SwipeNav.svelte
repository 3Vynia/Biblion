<script lang="ts">
  // Back and forward with two fingers on a touchpad, and with the side
  // buttons of the mouse. An arrow follows the fingers until it lets go.
  import { contextMenu } from '../lib/contextMenu.svelte'
  import { dialog } from '../lib/dialog.svelte'
  import { REACH, scrollsSideways, wheelGesture } from '../lib/gestures'
  import { ui } from '../lib/uiSettings.svelte'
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

  const set = $derived(ui.value.gestures)
  /** How far it has gone, from -1 (back) to 1 (forward). */
  let pulled = $state(0)

  const blocked = () => off || !!dialog.current || !!contextMenu.current
  const way = (n: number) => (set.reverse ? -n : n)

  const onwheel = wheelGesture({
    far: () => REACH[set.reach],
    takes: (axis, dir, e) => axis === 'x' && set.swipe && !blocked() && (way(dir) < 0 ? canBack : canForward) && !(e.target as HTMLElement).closest?.('[data-own-gestures]') && !scrollsSideways(e.target),
    pull: (_, part) => (pulled = (way(part) < 0 ? canBack : canForward) ? way(part) : 0),
    fire: (_, dir) => {
      if (way(dir) < 0) canBack && onback()
      else if (canForward) onforward()
    },
  })

  function onmouseup(e: MouseEvent) {
    if (e.button !== 3 && e.button !== 4) return
    // The web view would go through its own history, which is empty.
    e.preventDefault()
    if (blocked() || !set.sideButtons) return
    if (e.button === 3 && canBack) onback()
    else if (e.button === 4 && canForward) onforward()
  }
</script>

<svelte:window onwheelcapture={(e) => void onwheel(e)} {onmouseup} />

{#if pulled}
  {@const part = Math.min(1, Math.abs(pulled))}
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
