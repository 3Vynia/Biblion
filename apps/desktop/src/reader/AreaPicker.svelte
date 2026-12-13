<script lang="ts" module>
  /** The page under a point of the window, and where in it. */
  export function pagePoint(root: HTMLElement, clientX: number, clientY: number) {
    for (const el of document.elementsFromPoint(clientX, clientY)) {
      const page = root.contains(el) && el.closest<HTMLElement>('[data-page]')
      if (!page) continue
      const box = page.getBoundingClientRect()
      return { page: Number(page.dataset.page), box, x: (clientX - box.left) / box.width, y: (clientY - box.top) / box.height }
    }
    return null
  }
</script>

<script lang="ts">
  // Over the pages while an area is being marked: drag a rectangle on one of
  // them. The wheel still moves the pages.
  import { tr } from '../lib/i18n.svelte'
  import type { Chosen } from './pageNotes.svelte'

  interface Props {
    /** Holds the pages, each one with its `data-page`. */
    pages: HTMLElement | undefined
    onpick: (chosen: Chosen) => void
  }

  let { pages, onpick }: Props = $props()

  /** Shorter drags are clicks. */
  const MIN = 8

  let layer = $state<HTMLDivElement>()
  let start: { page: number; box: DOMRect; x: number; y: number } | null = null
  let drawn = $state<{ left: number; top: number; width: number; height: number } | null>(null)

  const within = (n: number, from: number, to: number) => Math.min(to, Math.max(from, n))

  function onpointerdown(e: PointerEvent) {
    const at = pages && pagePoint(pages, e.clientX, e.clientY)
    if (!at || e.button !== 0) return
    e.preventDefault()
    layer?.setPointerCapture(e.pointerId)
    start = { page: at.page, box: at.box, x: e.clientX, y: e.clientY }
  }

  function onpointermove(e: PointerEvent) {
    if (!start || !layer) return
    const { box } = start
    const x = within(e.clientX, box.left, box.right)
    const y = within(e.clientY, box.top, box.bottom)
    const origin = layer.getBoundingClientRect()
    drawn = {
      left: Math.min(x, start.x) - origin.left,
      top: Math.min(y, start.y) - origin.top,
      width: Math.abs(x - start.x),
      height: Math.abs(y - start.y),
    }
  }

  function onpointerup() {
    const from = start
    const d = drawn
    start = drawn = null
    if (!from || !d || !layer || d.width < MIN || d.height < MIN) return
    const origin = layer.getBoundingClientRect()
    const left = d.left + origin.left
    const top = d.top + origin.top
    const { box } = from
    const rect = { x: (left - box.left) / box.width, y: (top - box.top) / box.height, w: d.width / box.width, h: d.height / box.height }
    onpick({ x: left + d.width / 2, y: top, text: '', parts: [{ page: from.page, rects: [rect] }] })
  }

  function onwheel(e: WheelEvent) {
    if (!start) pages?.scrollBy({ top: e.deltaY, left: e.deltaX })
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="layer" bind:this={layer} {onpointerdown} {onpointermove} {onpointerup} onpointercancel={() => (start = drawn = null)} {onwheel}>
  <p>{tr('Drag over the page to mark an area')} <kbd>Esc</kbd></p>
  {#if drawn}
    <span style:left="{drawn.left}px" style:top="{drawn.top}px" style:width="{drawn.width}px" style:height="{drawn.height}px"></span>
  {/if}
</div>

<style>
  .layer {
    position: absolute;
    inset: 0;
    z-index: 2;
    overflow: hidden;
    cursor: crosshair;
    touch-action: none;
    user-select: none;
  }

  p {
    position: absolute;
    top: 14px;
    left: 50%;
    translate: -50% 0;
    margin: 0;
    padding: 8px 14px;
    border: 1px solid var(--r-border);
    border-radius: 99px;
    background: var(--r-chrome);
    color: var(--r-fg);
    font-size: 13px;
    white-space: nowrap;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.3);
    pointer-events: none;
  }

  kbd {
    margin-left: 6px;
    color: var(--r-muted);
    font: inherit;
    font-size: 12px;
  }

  span {
    position: absolute;
    border: 2px dashed var(--r-link);
    border-radius: 5px;
    background: color-mix(in srgb, var(--r-link) 16%, transparent);
    box-shadow: 0 0 0 1px rgb(0 0 0 / 0.35);
  }
</style>
