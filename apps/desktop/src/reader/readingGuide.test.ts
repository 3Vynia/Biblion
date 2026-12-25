import { describe, expect, it } from 'vitest'
import { nextLine, probes, type Line } from './readingGuide'

// Lines 20 high with 10 between, starting at 100.
const lineAt = (y: number): Line | null => {
  const i = Math.floor((y - 100) / 30)
  const top = 100 + i * 30
  return i >= 0 && i < 5 && y <= top + 20 ? { top, bottom: top + 20 } : null
}

describe('reading guide', () => {
  it('steps a whole line at a time, over the gaps', () => {
    expect(nextLine(lineAt, 110, 1)).toEqual({ top: 130, bottom: 150 })
    expect(nextLine(lineAt, 140, -1)).toEqual({ top: 100, bottom: 120 })
    expect(nextLine(lineAt, 125, 1)).toEqual({ top: 130, bottom: 150 }) // from a gap
    expect(nextLine(lineAt, 230, 1)).toBeNull() // the last line
  })

  it('looks across the column, inside it', () => {
    expect(probes(100, 0, 200).every((x) => x > 0 && x < 200)).toBe(true)
    expect(probes(100, 0, 200)[0]).toBe(100)
  })
})
