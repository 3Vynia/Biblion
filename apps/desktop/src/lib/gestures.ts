// What the touchpad and the mouse do, besides scrolling and clicking: two
// fingers sideways, the wheel over a page, pinching and the side buttons.
// Everything can be changed or turned off in Settings.

export type Reach = 'short' | 'normal' | 'long'
export type Edges = 'off' | 'narrow' | 'normal' | 'wide'
export type SideButtons = 'pages' | 'close' | 'off'

export interface GestureSettings {
  /** In the library: two fingers sideways go back and forward. */
  swipe: boolean
  /** In the library: so do the side buttons of the mouse. */
  sideButtons: boolean
  /** How far the fingers go before it counts. */
  reach: Reach
  /** Sideways gestures work the other way round. */
  reverse: boolean
  /** In a book: two fingers sideways turn the page. */
  readerSwipe: boolean
  /** In a book shown by pages: so does scrolling up and down. */
  readerScroll: boolean
  /** In a book: pinching, or Ctrl and the wheel, change the size. */
  readerZoom: boolean
  readerSide: SideButtons
  /** How much of each side of the page turns it with a click. */
  edges: Edges
}

export const DEFAULT_GESTURES: GestureSettings = {
  swipe: true,
  sideButtons: true,
  reach: 'normal',
  reverse: false,
  readerSwipe: true,
  readerScroll: true,
  readerZoom: true,
  readerSide: 'pages',
  edges: 'normal',
}

export function normalizeGestures(raw: unknown): GestureSettings {
  const r = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>
  const d = DEFAULT_GESTURES
  const bool = (k: keyof GestureSettings) => (typeof r[k] === 'boolean' ? r[k] : d[k]) as boolean
  const pick = <T extends string>(v: unknown, options: readonly T[], other: T) => (options.includes(v as T) ? (v as T) : other)
  return {
    swipe: bool('swipe'),
    sideButtons: bool('sideButtons'),
    reach: pick(r.reach, ['short', 'normal', 'long'], d.reach),
    reverse: bool('reverse'),
    readerSwipe: bool('readerSwipe'),
    readerScroll: bool('readerScroll'),
    readerZoom: bool('readerZoom'),
    readerSide: pick(r.readerSide, ['pages', 'close', 'off'], d.readerSide),
    edges: pick(r.edges, ['off', 'narrow', 'normal', 'wide'], d.edges),
  }
}

/** Pixels sideways for going back or forward; a page asks for half. */
export const REACH: Record<Reach, number> = { short: 130, normal: 240, long: 400 }

/** The part of the page, from 0 to 0.5, that turns it at each side. */
export const edgeWidth = (edges: Edges, normal: number) => ({ off: 0, narrow: 0.12, normal, wide: 0.42 })[edges]

export type Axis = 'x' | 'y'

interface Options {
  /** How far, in pixels, before it counts. */
  far: (axis: Axis) => number
  /** Whether this movement is ours; asked once, as it begins. */
  takes: (axis: Axis, dir: 1 | -1, e: WheelEvent) => boolean
  fire: (axis: Axis, dir: 1 | -1) => void
  /** How much it has gone so far, from -1 to 1. */
  pull?: (axis: Axis, part: number) => void
}

/** Fingers glide on after lifting: a pause this long ends the gesture. */
const REST_MS = 180
/** A step of a mouse wheel is at least this many pixels, all at once. */
const NOTCH = 40

/**
 * Turns wheel events into gestures. One movement of the fingers counts once,
 * however long it glides; each step of a mouse wheel counts by itself.
 * Returns whether the event was used.
 */
export function wheelGesture({ far, takes, fire, pull }: Options) {
  let axis: Axis | null = null
  let gone = 0
  let spent = false
  let notch = 0
  let timer: ReturnType<typeof setTimeout> | undefined

  const rest = () => {
    if (gone && axis) pull?.(axis, 0)
    axis = null
    gone = notch = 0
    spent = false
  }

  return (e: WheelEvent): boolean => {
    if (e.ctrlKey || e.shiftKey || (!e.deltaX && !e.deltaY)) return false
    clearTimeout(timer)
    timer = setTimeout(rest, REST_MS)
    const began = axis === null
    axis ??= Math.abs(e.deltaX) > Math.abs(e.deltaY) ? 'x' : 'y'
    const delta = axis === 'x' ? e.deltaX : e.deltaY
    if (!delta) return !spent && !began
    const dir = delta > 0 ? 1 : -1
    if (began && !takes(axis, dir, e)) {
      spent = true
      notch = 0
      return false
    }
    // A mouse wheel: whole steps, all of the same size.
    const size = Math.abs(delta)
    if (axis === 'y' && !e.deltaX && (e.deltaMode !== 0 || size >= NOTCH) && (began || size === notch)) {
      notch = size
      spent = true
      fire(axis, dir)
      return true
    }
    if (spent) return notch > 0
    gone += delta
    const part = gone / far(axis)
    if (Math.abs(part) < 1) {
      pull?.(axis, part)
      return true
    }
    const way = gone > 0 ? 1 : -1
    spent = true
    // Not a wheel, but it counts as used while it glides.
    notch = Infinity
    gone = 0
    pull?.(axis, 0)
    fire(axis, way)
    return true
  }
}

/** Pinching sends many small steps and the wheel a few big ones. */
export function zoomGesture(step: (dir: 1 | -1) => void) {
  let sum = 0
  return (e: WheelEvent) => {
    if (sum * e.deltaY < 0) sum = 0
    sum += e.deltaMode === 0 ? e.deltaY : e.deltaY * NOTCH
    if (Math.abs(sum) < NOTCH) return
    step(sum < 0 ? 1 : -1)
    sum = 0
  }
}

/** Whether something from `target` up to `top` scrolls sideways itself. */
export function scrollsSideways(target: EventTarget | null, top: Element | null = null) {
  for (let el = target as HTMLElement | null; el && el !== top && el !== document.body; el = el.parentElement) {
    if (el.scrollWidth > el.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(el).overflowX)) return true
    if (el.matches('input, textarea')) return true
  }
  return false
}

interface ReaderOptions {
  settings: () => GestureSettings
  /** Whether a movement can turn the page here and now. */
  turns: (axis: Axis, dir: 1 | -1) => boolean
  /** By where the page is: to its left (-1) or its right (1). */
  turn: (dir: 1 | -1) => void
  /** In the order of reading. */
  step: (dir: 1 | -1) => void
  zoom?: (dir: 1 | -1) => void
  close: () => void
}

/** The gestures over an open book. */
export function readerGestures({ settings, turns, turn, step, zoom, close }: ReaderOptions) {
  const turning = wheelGesture({
    far: (axis) => REACH[settings().reach] / (axis === 'x' ? 2 : 3),
    takes: (axis, dir) => (axis === 'x' ? settings().readerSwipe : settings().readerScroll) && turns(axis, dir),
    fire: (axis, dir) => (axis === 'y' ? step(dir) : turn(settings().reverse ? (-dir as 1 | -1) : dir)),
  })
  const zooming = zoomGesture((dir) => zoom?.(dir))
  return {
    wheel(e: WheelEvent) {
      if (e.ctrlKey) {
        // Never the zoom of the window itself.
        e.preventDefault()
        if (settings().readerZoom) zooming(e)
      } else if (turning(e) && e.cancelable) e.preventDefault()
    },
    mouseup(e: MouseEvent) {
      if (e.button !== 3 && e.button !== 4) return
      e.preventDefault()
      const what = settings().readerSide
      if (what === 'pages') step(e.button === 3 ? -1 : 1)
      else if (what === 'close' && e.button === 3) close()
    },
  }
}
