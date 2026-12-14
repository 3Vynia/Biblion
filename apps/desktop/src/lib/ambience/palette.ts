// Colours of the ambience visual: by mode, shifted by the time of day.

import type { Mode } from './settings'

const BASE: Record<Mode, [string, string, string]> = {
  read: ['#f2b56b', '#d9785b', '#7c4f8c'],
  focus: ['#6fc3c0', '#4a86c9', '#3b4c8f'],
  relax: ['#9ad0a4', '#e0b26a', '#c7738c'],
  sleep: ['#6d6fc4', '#3a3f86', '#1e2150'],
}

/** Three colours for the orb; evenings get warmer, nights deeper. */
export function palette(mode: Mode, hour: number): [string, string, string] {
  const [a, b, c] = BASE[mode]
  const h = ((hour % 24) + 24) % 24
  if (mode !== 'sleep' && (h >= 21 || h < 5)) return [b, c, '#1c1d3a']
  if (h >= 17 && h < 21) return [a, '#e08a5b', c]
  return [a, b, c]
}

type Art = [string, string, string]

/** The light of each scene. */
const SCENES: Record<string, Art> = {
  'reading-room': ['#f2b56b', '#c9694a', '#5d3566'],
  'rainy-library': ['#7fb0c9', '#4c6a8f', '#2b3157'],
  cabin: ['#ffab5c', '#c24f36', '#4a1f33'],
  seaside: ['#8fdcd2', '#3f8fb5', '#24507f'],
  forest: ['#b9d67a', '#4f9468', '#1f4d4a'],
  'night-train': ['#e9b36a', '#4b4c86', '#1d2148'],
  sofa: ['#f0b7a0', '#b0627a', '#553058'],
  temple: ['#d9c48a', '#7f8f6a', '#3a4a55'],
  'deep-focus': ['#6fc3c0', '#4a86c9', '#3b4c8f'],
  abandoned: ['#8a93a8', '#4a5068', '#20222f'],
  'night-reading': ['#8e8fe0', '#454a9c', '#1e2150'],
}

/** The colours of a scene, or of its mood when it is one of the user's. */
export const sceneArt = (id: string | undefined, mode: Mode, hour: number): Art => (id && SCENES[id]) || palette(mode, hour)
