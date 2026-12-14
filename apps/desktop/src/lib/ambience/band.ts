// Writes the music the recorded instruments play: short pieces without end,
// each with its own key, chords, pace and little tune, so that none is heard
// twice. No audio here, so that it can be tested; `player.ts` plays it.

import { rng } from './noise'
import type { Ensemble, Mode } from './settings'

export type InstrumentId = 'piano' | 'guitar' | 'electric' | 'cello' | 'harp'

/** The notes recorded (MIDI), the seconds each one takes in the file, and how loud the file was before filling it. */
export const INSTRUMENTS: Record<InstrumentId, { notes: number[]; slot: number; gain: number }> = {
  guitar: { notes: [38, 40, 43, 47, 50, 53, 55, 57, 59, 61, 63, 65, 67, 70, 72, 74, 76, 78], slot: 5, gain: 1 },
  piano: { notes: [36, 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84], slot: 8, gain: 0.763 },
  electric: { notes: [40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 69, 72, 75], slot: 7, gain: 0.698 },
  cello: { notes: [36, 39, 42, 45, 48, 51, 54, 57, 60, 63, 66, 69], slot: 6, gain: 0.841 },
  harp: { notes: [38, 41, 45, 52, 55, 59, 62, 65, 69, 72, 76, 79], slot: 4, gain: 0.85 },
}

/** The recorded note to use for another one, and how much faster to play it. */
export function nearest(inst: InstrumentId, midi: number): { index: number; rate: number } {
  const { notes } = INSTRUMENTS[inst]
  let index = 0
  notes.forEach((n, i) => {
    if (Math.abs(n - midi) < Math.abs(notes[index] - midi)) index = i
  })
  return { index, rate: 2 ** ((midi - notes[index]) / 12) }
}

export interface Note {
  /** Seconds from the start of the bar. */
  at: number
  inst: InstrumentId
  midi: number
  level: number
  /** The tune, or what goes under it: each has its own place in the room. */
  lead: boolean
  /** Seconds it is held; without it, it rings until it dies. */
  length?: number
  /** Seconds to come in, for bows. */
  attack?: number
}

export interface Bar {
  seconds: number
  notes: Note[]
  /** Soft strings held under the whole bar. */
  pads: { midi: number; level: number }[]
  /** Every pitch class of its chord. */
  chord: number[]
}

/** Who plays in each ensemble: the first one leads. */
export const PLAYERS: Record<Exclude<Ensemble, 'auto' | 'glow'>, InstrumentId[]> = {
  guitar: ['guitar', 'cello'],
  piano: ['piano', 'harp', 'cello'],
  electric: ['electric', 'cello'],
  harp: ['harp', 'cello'],
  strings: ['cello', 'piano'],
}
export type Playing = keyof typeof PLAYERS

const FITS: Record<Mode, Playing[]> = {
  read: ['guitar', 'piano', 'harp', 'electric'],
  focus: ['piano', 'electric', 'guitar'],
  relax: ['guitar', 'harp', 'strings', 'piano'],
  sleep: ['electric', 'strings', 'piano'],
}

/** Who plays next when Biblion chooses: never the same ones twice in a row. */
export function pickEnsemble(mode: Mode, last: Playing | null, random: () => number): Playing {
  const able = FITS[mode].filter((e) => e !== last)
  return able[Math.floor(random() * able.length)]
}

const QUALITY = { maj: [0, 4, 7], add9: [0, 7, 14, 16], maj7: [0, 4, 7, 11], min: [0, 3, 7], min7: [0, 3, 7, 10], min9: [0, 7, 14, 15], sus2: [0, 2, 7], sus4: [0, 5, 7] }
type Chord = [root: number, quality: keyof typeof QUALITY]

/** Chords that go round without asking for an ending. */
const MOODS: Record<Mode, { scale: number[]; pace: number; calm: number; rounds: Chord[][] }> = {
  read: {
    scale: [0, 2, 4, 7, 9],
    pace: 1,
    calm: 0,
    rounds: [
      [[0, 'add9'], [9, 'min7'], [5, 'maj7'], [7, 'sus4']],
      [[0, 'maj'], [4, 'min7'], [5, 'add9'], [5, 'maj7']],
      [[9, 'min7'], [5, 'maj7'], [0, 'add9'], [7, 'maj']],
      [[5, 'maj7'], [0, 'maj'], [2, 'min7'], [9, 'min7']],
      [[0, 'add9'], [7, 'sus4'], [9, 'min7'], [5, 'add9']],
    ],
  },
  focus: {
    scale: [0, 2, 3, 7, 10],
    pace: 1.1,
    calm: 0.05,
    rounds: [
      [[0, 'min7'], [5, 'maj'], [0, 'min9'], [10, 'maj']],
      [[0, 'min9'], [3, 'maj7'], [10, 'add9'], [5, 'sus2']],
      [[0, 'min7'], [10, 'maj'], [3, 'maj7'], [5, 'maj']],
    ],
  },
  relax: {
    scale: [0, 2, 4, 7, 9],
    pace: 0.88,
    calm: 0.15,
    rounds: [
      [[0, 'maj7'], [5, 'maj7'], [0, 'add9'], [5, 'add9']],
      [[0, 'add9'], [2, 'min7'], [5, 'maj7'], [0, 'maj']],
      [[5, 'maj7'], [9, 'min7'], [2, 'min9'], [0, 'add9']],
    ],
  },
  sleep: {
    scale: [0, 3, 5, 7, 10],
    pace: 0.74,
    calm: 0.35,
    rounds: [
      [[0, 'min9'], [8, 'maj7'], [3, 'add9'], [10, 'sus2']],
      [[0, 'min7'], [5, 'min7'], [8, 'maj7'], [0, 'min9']],
      [[0, 'min9'], [10, 'add9'], [8, 'maj7'], [8, 'add9']],
    ],
  },
}

const pc = (m: number) => ((m % 12) + 12) % 12

/** The first note of that class from `low` up. */
const from = (low: number, cls: number) => low + pc(cls - low)

/** Notes of a chord from `low` to `high`, with room between them. */
function spread(classes: number[], low: number, high: number, count: number, gap = 3): number[] {
  const out: number[] = []
  for (let m = low; m <= high && out.length < count; m++) {
    if (classes.includes(pc(m)) && (!out.length || m - out[out.length - 1] >= gap)) out.push(m)
  }
  return out
}

/** Order of the fingers (0 is the thumb) on the eight halves of a bar of four. */
const FINGERS = [
  [0, 2, 3, 4, 3, 2, 1, 2],
  [0, 1, 3, 2, 4, 2, 3, 1],
  [0, 2, 4, 3, 1, 3, 2, 3],
  [0, 3, 2, 4, 1, 4, 3, 2],
]
/** Little tunes: when (beats) and how many steps from the note before. */
const TUNES: [number, number][][] = [
  [[0, 0], [1.5, -1], [2, 1]],
  [[0, 0], [1, 1], [2, 1], [3.5, -2]],
  [[0, 0], [0.5, -1], [2, -1]],
  [[0, 0], [2, 2], [3, -1]],
  [[0, 0], [1, -1], [1.5, -1], [3, 2]],
]
const LEAD: Record<Playing, [low: number, high: number]> = {
  guitar: [64, 77],
  piano: [67, 82],
  electric: [59, 75],
  harp: [67, 80],
  strings: [64, 79],
}

export interface PieceOptions {
  mode: Mode
  ensemble: Playing
  /** 0 – 1: how many notes, and how fast. */
  energy: number
  seed: number
}

/** One piece, whole. The same options give the same piece. */
export function compose({ mode, ensemble, energy, seed }: PieceOptions): Bar[] {
  const random = rng(seed)
  const between = (a: number, b: number) => a + random() * (b - a)
  const pick = <T>(list: readonly T[]) => list[Math.floor(random() * list.length)]
  const mood = MOODS[mode]
  // Guitars like the keys of their open strings.
  const key = ensemble === 'guitar' ? pick([0, 2, 4, 7, 9]) : Math.floor(random() * 12)
  const first = pick(mood.rounds)
  const second = pick(mood.rounds.filter((r) => r !== first))
  const form = pick([[first, first, second, first], [first, first, second, second, first], [first, second, first, second, first]])
  const tune = pick(TUNES)
  const answer = tune.map(([at, step]): [number, number] => [at, -step])
  const fingers = pick(FINGERS)
  const otherFingers = pick(FINGERS.filter((f) => f !== fingers))
  const beat = 60 / (between(62, 70) * mood.pace * (0.86 + energy * 0.28))
  // The piano and the electric guitar breathe more than they count.
  const free = ensemble === 'piano' || ensemble === 'electric' || ensemble === 'strings'
  const beats = free ? 10 : 8
  const rounds = form.flat()
  const scale = mood.scale.map((d) => pc(d + key))
  const [low, high] = LEAD[ensemble]
  const ladder = Array.from({ length: high - low + 1 }, (_, i) => low + i).filter((m) => scale.includes(pc(m)))
  let last = Math.floor(ladder.length / 2)
  const tunes = 0.45 + energy * 0.5 - mood.calm

  const bars = rounds.map(([root, quality], n): Bar => {
    const ending = n === rounds.length - 1
    const at = n / rounds.length
    // Grows until two thirds of it, and goes away.
    const swell = 0.82 + 0.18 * Math.sin(Math.min(1, at * 1.5) * Math.PI * 0.5) - (at > 0.75 ? (at - 0.75) * 0.5 : 0)
    const bass = pc(root + key)
    const chord = [...new Set(QUALITY[quality].map((d) => pc(d + bass)))]
    const notes: Note[] = []
    const play = (inst: InstrumentId, time: number, midi: number, level: number, lead = false, held?: { length: number; attack: number }) =>
      notes.push({ inst, at: Math.max(0, time + (random() - 0.5) * 0.03), midi, level: level * swell * between(0.9, 1.06), lead, ...held })
    const seconds = beats * beat * (ending ? 1.25 : between(0.985, 1.015))
    const full = n > 0 && !ending

    if (ensemble === 'guitar') {
      const thumb = from(40, bass)
      const hand = [thumb, ...spread(chord, Math.max(50, thumb + 5), 69, 4)]
      const order = (n >> 2) % 2 ? otherFingers : fingers
      for (let half = 0; half < 2; half++) {
        for (let i = 0; i < 8; i++) {
          if (ending && (half || i > 4)) break
          const strong = i % 4 === 0
          if (!strong && random() > (full ? 0.5 + energy * 0.45 - mood.calm : 0.45)) continue
          const finger = order[i]
          const string = half && i === 0 ? hand[1] : hand[Math.min(finger, hand.length - 1)]
          play('guitar', (half * 4 + i / 2) * beat, string, i === 0 ? 0.72 : strong ? 0.5 : 0.42)
        }
      }
    } else if (ensemble === 'piano') {
      const left = from(36, bass)
      const hand = [left, ...spread(chord, 52, 70, 3)]
      hand.forEach((m, i) => play('piano', i * between(0.05, 0.11), m, i ? 0.46 : 0.6))
      if (full && random() < 0.25 + energy * 0.5) play('piano', 4 * beat, left + 12, 0.34)
    } else if (ensemble === 'electric') {
      const hand = [from(40, bass), ...spread(chord, 52, 67, 3)]
      hand.forEach((m, i) => play('electric', i * 0.13, m, i ? 0.42 : 0.58))
      if (full && random() < 0.2 + energy * 0.5) hand.slice(1).forEach((m, i) => play('electric', (5 + i / 2) * beat, m, 0.3))
    } else if (ensemble === 'harp') {
      const up = [from(40, bass), ...spread(chord, 50, 76, 7)]
      const way = n % 2 ? [...up, ...up.slice(1, -1).reverse()] : up
      const step = (beats * beat * 0.75) / way.length
      way.forEach((m, i) => {
        if (i && random() > 0.62 + energy * 0.4 - mood.calm) return
        play('harp', i * step, m, i ? 0.42 : 0.62)
      })
    } else {
      const under = from(36, bass)
      const [inner] = spread(chord.filter((c) => c !== bass), 50, 62, 1)
      play('cello', 0, under, 0.44, false, { length: Math.min(5, seconds * 0.6), attack: 1.6 })
      if (full && inner) play('cello', seconds * 0.42, inner, 0.34, true, { length: Math.min(4.6, seconds * 0.5), attack: 1.4 })
    }

    // The tune: not at the beginning, nor all the time.
    const turn = n % 4
    if (n > 1 && !ending && (turn === 1 || turn === 3 || random() < 0.3) && random() < tunes && ladder.length) {
      const inst = ensemble === 'strings' ? 'piano' : PLAYERS[ensemble][0]
      const own = form[n >> 2] === first
      let step = last + Math.round(between(-1.4, 1.4))
      const start = free ? between(3, 4) : 0.5
      ;(own ? tune : answer).forEach(([when, move], k) => {
        step = Math.max(0, Math.min(ladder.length - 1, step + move))
        if (!k) {
          // It starts on a note of the chord, the nearest one.
          const fits = ladder.map((m, i) => i).filter((i) => chord.includes(pc(ladder[i])))
          if (fits.length) step = fits.reduce((a, b) => (Math.abs(b - step) < Math.abs(a - step) ? b : a))
        } else if (random() > 0.75 + energy * 0.25) return
        play(inst, (start + when * (free ? 1.15 : 1)) * beat, ladder[step], 0.6 - k * 0.06, true)
      })
      last = step
    }
    // Someone else now and then.
    if (ensemble === 'piano' && full && n % 3 === 2) {
      spread(chord, 64, 79, 3).forEach((m, i) => play('harp', (6.3 + i * 0.55) * beat, m, 0.2))
    }
    if (ensemble !== 'strings' && n > 2 && !ending && n % 2 === 0) {
      const deep = from(ensemble === 'guitar' || ensemble === 'harp' ? 48 : 43, bass)
      play('cello', 0.1, deep, ensemble === 'harp' ? 0.26 : 0.21, false, { length: Math.min(5, seconds * 0.6), attack: 1.5 })
    }

    const padLevel = { guitar: 0.3, piano: 0.5, electric: 0.5, harp: 0.42, strings: 0.65 }[ensemble] * swell
    const pads = [{ midi: from(36, bass), level: padLevel }, ...spread(chord, 50, 67, 3).map((midi) => ({ midi, level: padLevel * 0.8 }))]
    return { seconds, notes: notes.filter((x) => x.at < seconds).sort((a, b) => a.at - b.at), pads, chord }
  })
  return bars
}
