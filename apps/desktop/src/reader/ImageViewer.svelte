<script lang="ts">
  // A picture from a book, on its own over the whole window: the wheel or the
  // buttons zoom, dragging moves it, a double click goes between whole and
  // close up, and Esc or a click outside closes it.
  import { fade } from 'svelte/transition'
  import Icon from '../components/Icon.svelte'
  import { tr } from '../lib/i18n.svelte'
  import { ms } from '../lib/motion'

  let { src, alt = '', onclose }: { src: string; alt?: string; onclose: () => void } = $props()

  const MIN = 1
  const MAX = 6
  let scale = $state(1)
  let x = $state(0)
  let y = $state(0)
  let drag: { px: number; py: number; x: number; y: number; moved: boolean } | null = null

  function zoomAt(next: number, cx = 0, cy = 0) {
    const to = Math.min(MAX, Math.max(MIN, next))
    // Keep the point under the pointer where it is.
    x = cx - ((cx - x) * to) / scale
    y = cy - ((cy - y) * to) / scale
    scale = to
    if (to === 1) x = y = 0
  }

  function centred(e: MouseEvent | WheelEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    return [e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2] as const
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault()
    zoomAt(scale * (e.deltaY < 0 ? 1.15 : 1 / 1.15), ...centred(e))
  }

  function onDown(e: PointerEvent) {
    if (e.button !== 0) return
    drag = { px: e.clientX, py: e.clientY, x, y, moved: false }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }

  function onMove(e: PointerEvent) {
    if (!drag) return
    const dx = e.clientX - drag.px
    const dy = e.clientY - drag.py
    if (Math.abs(dx) + Math.abs(dy) > 4) drag.moved = true
    if (scale > 1) {
      x = drag.x + dx
      y = drag.y + dy
    }
  }

  function onUp(e: PointerEvent) {
    const wasDrag = drag?.moved
    drag = null
    // A click on the dark around the picture closes it.
    if (!wasDrag && e.target === e.currentTarget && scale === 1) onclose()
  }

  function onKey(e: KeyboardEvent) {
    const keys: Record<string, () => void> = {
      Escape: onclose,
      '+': () => zoomAt(scale * 1.4),
      '=': () => zoomAt(scale * 1.4),
      '-': () => zoomAt(scale / 1.4),
      '0': () => zoomAt(1),
    }
    const act = keys[e.key]
    if (!act) return
    e.preventDefault()
    e.stopPropagation()
    act()
  }
</script>

<svelte:window onkeydowncapture={onKey} />

<div class="viewer" role="dialog" aria-modal="true" aria-label={alt || tr('Picture')} transition:fade={{ duration: ms(160) }}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="area"
    class:zoomed={scale > 1}
    onwheel={onWheel}
    onpointerdown={onDown}
    onpointermove={onMove}
    onpointerup={onUp}
    ondblclick={(e) => zoomAt(scale > 1 ? 1 : 2.5, ...centred(e))}
  >
    <img {src} {alt} draggable="false" style:transform="translate({x}px, {y}px) scale({scale})" />
  </div>
  <div class="tools">
    <button class="icon" onclick={() => zoomAt(scale / 1.4)} disabled={scale <= MIN} title={tr('Zoom out (-)')} aria-label={tr('Zoom out')}><Icon name="minus" size={18} /></button>
    <span class="level">{Math.round(scale * 100)}%</span>
    <button class="icon" onclick={() => zoomAt(scale * 1.4)} disabled={scale >= MAX} title={tr('Zoom in (+)')} aria-label={tr('Zoom in')}><Icon name="plus" size={18} /></button>
    <button class="icon" onclick={onclose} title={tr('Close (Esc)')} aria-label={tr('Close')}><Icon name="close" size={18} /></button>
  </div>
</div>

<style>
  .viewer {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: rgb(0 0 0 / 0.88);
    backdrop-filter: blur(6px);
  }

  .area {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    overflow: hidden;
    cursor: zoom-in;
    touch-action: none;
  }

  .area.zoomed {
    cursor: grab;
  }

  img {
    max-width: calc(100vw - 48px);
    max-height: calc(100vh - 96px);
    object-fit: contain;
    transform-origin: center;
    user-select: none;
    pointer-events: none;
    background: white;
    box-shadow: 0 20px 60px rgb(0 0 0 / 0.5);
  }

  .tools {
    position: absolute;
    left: 50%;
    bottom: 20px;
    translate: -50% 0;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px;
    border-radius: 999px;
    background: rgb(20 20 20 / 0.8);
    color: white;
  }

  .tools .icon {
    color: inherit;
  }

  .level {
    min-width: 52px;
    text-align: center;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
</style>
