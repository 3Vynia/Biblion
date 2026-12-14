import { describe, expect, it } from 'vitest'
import { INSTRUMENTS, PLAYERS, compose, nearest, pickEnsemble, type Playing } from './band'
import { rng } from './noise'
import { MODES } from './settings'

const ensembles = Object.keys(PLAYERS) as Playing[]

describe('the band', () => {
  it('writes whole pieces that their players can play', () => {
    for (const { id: mode } of MODES)
      for (const ensemble of ensembles)
        for (let seed = 1; seed < 12; seed++) {
          const bars = compose({ mode, ensemble, energy: (seed % 5) / 4, seed })
          const seconds = bars.reduce((t, b) => t + b.seconds, 0)
          expect(seconds).toBeGreaterThan(80)
          expect(seconds).toBeLessThan(420)
          for (const b of bars) {
            expect(b.notes.length).toBeGreaterThan(0)
            expect(b.pads.length).toBeGreaterThan(1)
            for (const n of b.notes) {
              expect(PLAYERS[ensemble]).toContain(n.inst)
              // Recordings stretched more than this sound false.
              const { rate } = nearest(n.inst, n.midi)
              expect(rate).toBeGreaterThan(0.79)
              expect(rate).toBeLessThan(1.27)
              expect(n.at).toBeGreaterThanOrEqual(0)
              expect(n.level).toBeLessThan(1)
              if (!n.lead) expect(b.chord).toContain(n.midi % 12)
            }
          }
        }
  })

  it('is the same piece with the same seed, and another one with another', () => {
    const one = { mode: 'read', ensemble: 'guitar', energy: 0.5, seed: 7 } as const
    expect(compose(one)).toEqual(compose(one))
    expect(compose(one)).not.toEqual(compose({ ...one, seed: 8 }))
  })

  it('plays more when there is more energy', () => {
    const notes = (energy: number) => [1, 2, 3, 4, 5].flatMap((seed) => compose({ mode: 'read', ensemble: 'guitar', energy, seed })).reduce((n, b) => n + b.notes.length, 0)
    expect(notes(1)).toBeGreaterThan(notes(0) * 1.2)
  })

  it('never calls the same players twice in a row', () => {
    const random = rng(3)
    for (const { id } of MODES) {
      let last: Playing | null = null
      for (let i = 0; i < 40; i++) {
        const next = pickEnsemble(id, last, random)
        expect(next).not.toBe(last)
        last = next
      }
    }
  })

  it('finds the recording of each note', () => {
    expect(nearest('piano', 60)).toEqual({ index: INSTRUMENTS.piano.notes.indexOf(60), rate: 1 })
    expect(nearest('piano', 61).rate).toBeCloseTo(1.0595, 3)
  })
})
