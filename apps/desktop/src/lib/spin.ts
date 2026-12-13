// Turns discs and reels with some weight: they speed up, and slow down until
// they stop where they are, instead of jumping back to the start.

import { reducedMotion } from './motion'

/** Seconds to reach full speed, and to stop. */
const SPEED_UP = 0.8
const SLOW_DOWN = 1.3

export interface Turn {
  /** Degrees turned, and how to time them so that the speed changes evenly. */
  degrees: number
  easing: string
}

/** From a speed to another one (degrees per second) in some seconds. */
export function changeSpeed(from: number, to: number, seconds: number): Turn {
  const degrees = ((from + to) / 2) * seconds
  if (!degrees) return { degrees: 0, easing: 'linear' }
  const first = (from * seconds) / degrees / 3
  const last = 1 - (to * seconds) / degrees / 3
  return { degrees, easing: `cubic-bezier(0.333333, ${+first.toFixed(6)}, 0.666667, ${+last.toFixed(6)})` }
}

export interface Spin {
  playing: boolean
  /** Seconds of a whole turn; below zero, the other way round. */
  seconds: number
}

/** Svelte action: `use:spin={{ playing, seconds: 6 }}`. */
export function spin(node: Element, options: Spin) {
  let { playing } = options
  let angle = 0
  let move: { animation: Animation; degrees: number; from: number; to: number } | null = null
  const full = 360 / options.seconds

  function run(degrees: number, seconds: number, from: number, to: number, timing: KeyframeAnimationOptions) {
    const animation = node.animate([{ transform: `rotate(${angle}deg)` }, { transform: `rotate(${angle + degrees}deg)` }], { duration: seconds * 1000, fill: 'forwards', ...timing })
    move?.animation.cancel()
    move = { animation, degrees, from, to }
    return animation
  }

  const cruise = () => run(Math.sign(full) * 360, Math.abs(options.seconds), full, full, { iterations: Infinity })

  /** Where it is now, and how fast it goes. */
  function read(): number {
    if (!move) return 0
    const { animation, degrees, from, to } = move
    const timing = animation.effect?.getComputedTiming()
    angle = (angle + degrees * (timing?.progress ?? 1)) % 360
    const done = from === to ? 1 : Math.min(1, Number(animation.currentTime ?? 0) / Number(timing?.duration || 1))
    return from + (to - from) * done
  }

  function change() {
    if (!move && !playing) return
    if (reducedMotion()) {
      move?.animation.cancel()
      move = null
      return
    }
    const from = read()
    const to = playing ? full : 0
    const seconds = playing ? SPEED_UP : SLOW_DOWN
    const { degrees, easing } = changeSpeed(from, to, seconds)
    const ramp = run(degrees, seconds, from, to, { easing })
    if (!playing) return
    ramp.onfinish = () => {
      if (move?.animation !== ramp) return
      const end = Number(ramp.startTime ?? 0) + seconds * 1000
      angle = (angle + degrees) % 360
      // It goes on from the very moment the other one ended.
      cruise().startTime = end
    }
  }

  if (playing) change()

  return {
    update(next: Spin) {
      if (next.playing === playing) return
      playing = next.playing
      change()
    },
    destroy: () => move?.animation.cancel(),
  }
}
