import { describe, expect, it } from 'vitest'
import { changeSpeed } from './spin'

describe('discs with weight', () => {
  it('starts and stops evenly', () => {
    // Half of what it would turn at full speed.
    expect(changeSpeed(60, 0, 1)).toEqual({ degrees: 30, easing: 'cubic-bezier(0.333333, 0.666667, 0.666667, 1)' })
    expect(changeSpeed(0, 60, 1)).toEqual({ degrees: 30, easing: 'cubic-bezier(0.333333, 0, 0.666667, 0.333333)' })
  })

  it('keeps its speed when it is stopped half way', () => {
    expect(changeSpeed(60, 60, 1).easing).toBe('cubic-bezier(0.333333, 0.333333, 0.666667, 0.666667)')
    expect(changeSpeed(-90, 0, 2).degrees).toBe(-90)
    expect(changeSpeed(0, 0, 1)).toEqual({ degrees: 0, easing: 'linear' })
  })
})
