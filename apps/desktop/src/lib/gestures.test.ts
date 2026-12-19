import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { DEFAULT_GESTURES, normalizeGestures, readerGestures, wheelGesture, zoomGesture } from './gestures'

const wheel = (deltaX: number, deltaY: number, more = {}) => ({ deltaX, deltaY, deltaMode: 0, ctrlKey: false, shiftKey: false, cancelable: true, preventDefault() {}, ...more }) as unknown as WheelEvent

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

describe('wheelGesture', () => {
  const make = (takes = true) => {
    const fire = vi.fn()
    const gesture = wheelGesture({ far: () => 100, takes: () => takes, fire })
    return { fire, feed: (x: number, y: number) => gesture(wheel(x, y)) }
  }

  it('counts one movement once, however long it glides', () => {
    const { fire, feed } = make()
    for (let i = 0; i < 40; i++) feed(20, 3)
    expect(fire.mock.calls).toEqual([['x', 1]])
    vi.advanceTimersByTime(300)
    for (let i = 0; i < 6; i++) feed(-20, 0)
    expect(fire).toHaveBeenLastCalledWith('x', -1)
  })

  it('a scroll never becomes a sideways gesture', () => {
    const { fire, feed } = make()
    feed(1, 8)
    for (let i = 0; i < 10; i++) feed(60, 1)
    expect(fire).not.toHaveBeenCalledWith('x', 1)
  })

  it('forgets short movements, and leaves alone what is not its own', () => {
    const { fire, feed } = make()
    feed(60, 0)
    vi.advanceTimersByTime(300)
    feed(60, 0)
    expect(fire).not.toHaveBeenCalled()
    const other = make(false)
    expect(other.feed(0, 120)).toBe(false)
    expect(other.fire).not.toHaveBeenCalled()
  })

  it('each step of a mouse wheel counts', () => {
    const { fire, feed } = make()
    for (let i = 0; i < 3; i++) feed(0, 120)
    expect(fire).toHaveBeenCalledTimes(3)
  })

  it('two fingers up or down turn one page, even gliding fast', () => {
    const { fire, feed } = make()
    for (const d of [4, 18, 37, 61, 80, 72, 55, 41, 30, 12, 5]) feed(0, d)
    expect(fire).toHaveBeenCalledTimes(1)
  })
})

it('pinching adds up small steps', () => {
  const step = vi.fn()
  const zoom = zoomGesture(step)
  for (let i = 0; i < 9; i++) zoom(wheel(0, -5))
  expect(step.mock.calls).toEqual([[1]])
  zoom(wheel(0, 120))
  expect(step).toHaveBeenLastCalledWith(-1)
})

it('a book follows its settings', () => {
  const s = { ...DEFAULT_GESTURES }
  const [turn, step, close] = [vi.fn(), vi.fn(), vi.fn()]
  const g = readerGestures({ settings: () => s, turns: () => true, turn, step, close })
  g.wheel(wheel(200, 0))
  expect(turn).toHaveBeenLastCalledWith(1)
  vi.advanceTimersByTime(300)
  s.reverse = true
  g.wheel(wheel(200, 0))
  expect(turn).toHaveBeenLastCalledWith(-1)
  vi.advanceTimersByTime(300)
  s.readerSwipe = s.readerScroll = false
  g.wheel(wheel(200, 0))
  expect(turn).toHaveBeenCalledTimes(2)
  const side = (button: number) => g.mouseup({ button, preventDefault() {} } as MouseEvent)
  side(4)
  expect(step).toHaveBeenLastCalledWith(1)
  s.readerSide = 'close'
  side(3)
  expect(close).toHaveBeenCalledTimes(1)
})

it('odd settings fall back', () => {
  expect(normalizeGestures({ reach: 'far', swipe: 'yes', edges: 'off' })).toEqual({ ...DEFAULT_GESTURES, edges: 'off' })
  expect(normalizeGestures(null)).toEqual(DEFAULT_GESTURES)
})
