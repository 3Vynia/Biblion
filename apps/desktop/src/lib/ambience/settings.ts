// Ambience preferences: a generative soundscape (the heart of it, in the
// spirit of adaptive "functional music"), optional nature/room textures
// mixed under it, scenes (named mixes), the sleep timer and options.

import { msg, tr } from '../i18n.svelte'

export type Mode = 'read' | 'focus' | 'relax' | 'sleep'

/** Who plays: Biblion chooses for each piece, some instruments, or soft lights of sound. */
export type Ensemble = 'auto' | 'guitar' | 'piano' | 'electric' | 'harp' | 'strings' | 'glow'

export const ENSEMBLES: { id: Ensemble; label: string; hint: string }[] = [
  { id: 'auto', label: msg('A bit of everything'), hint: msg('Different players in each piece') },
  { id: 'guitar', label: msg('Spanish guitar'), hint: msg('With a cello behind') },
  { id: 'piano', label: msg('Piano'), hint: msg('With harp and cello') },
  { id: 'electric', label: msg('Night guitar'), hint: msg('Electric, soft and trembling') },
  { id: 'harp', label: msg('Harp'), hint: msg('Slow waves of strings') },
  { id: 'strings', label: msg('Cellos'), hint: msg('Long notes, a little piano') },
  { id: 'glow', label: msg('Soft lights'), hint: msg('No instruments, only glow') },
]

export interface SoundscapeState {
  on: boolean
  mode: Mode
  ensemble: Ensemble
  volume: number
  /** 0 – 1: how many notes and how much movement. */
  energy: number
  /** 0 – 1: dark and soft → bright and open. */
  warmth: number
  /** Follow the time of day (brighter mornings, darker nights). */
  adaptToTime: boolean
  /** Answer page turns with a soft note; calm down when reading slows. */
  reactToReading: boolean
}

export const MODES: { id: Mode; label: string; hint: string }[] = [
  { id: 'read', label: msg('Read||mood'), hint: msg('Warm and unobtrusive') },
  { id: 'focus', label: msg('Focus||mood'), hint: msg('Steady, with a gentle pulse') },
  { id: 'relax', label: msg('Relax||mood'), hint: msg('Slow and open') },
  { id: 'sleep', label: msg('Sleep||mood'), hint: msg('Low, dark and very slow') },
]

export type LayerId =
  | 'rain' | 'thunder' | 'wind' | 'waves' | 'stream' | 'birds' | 'night' | 'chimes'
  | 'fire' | 'cat' | 'train' | 'clock' | 'vinyl'
  | 'brown' | 'green' | 'pink' | 'white'

export interface LayerState {
  on: boolean
  /** 0 – 1 */
  volume: number
  /** 0 – 1, meaning depends on the layer (see LAYERS). */
  tone: number
}

export interface Scene {
  id: string
  name: string
  /** The soundscape's mode and levels, or absent when the scene has none. */
  soundscape?: Pick<SoundscapeState, 'mode' | 'volume' | 'energy' | 'warmth'> & { ensemble?: Ensemble }
  layers: Partial<Record<LayerId, Pick<LayerState, 'volume' | 'tone'>>>
}

export interface AmbienceSettings {
  master: number
  /** 0 – 1: from a small room to a great hall. */
  space: number
  /** The sounds come and go a little, as outside. */
  drift: boolean
  soundscape: SoundscapeState
  layers: Record<LayerId, LayerState>
  /** Start the ambience when a book opens. */
  autoStart: boolean
  /** A soft paper sound on every page turn. */
  pageTurn: boolean
  pageTurnVolume: number
  /** Last chosen sleep timer, in minutes (0 = off). */
  timerMinutes: number
  /** Mixes saved by the user. */
  scenes: Scene[]
  /** The user's own music folder (chosen in the backend). */
  music: MusicState
}

export interface MusicState {
  on: boolean
  volume: number
  shuffle: boolean
  /** A song, then a piece of the soundscape, and so on; or both at once. */
  turns: boolean
}

export interface LayerInfo {
  id: LayerId
  label: string
  group: 'Nature' | 'Indoors' | 'Noise'
  /** Labels for the two ends of the tone slider, if the layer has one. */
  tone?: [string, string]
}

export const LAYERS: LayerInfo[] = [
  { id: 'rain', label: msg('Rain'), group: msg('Nature'), tone: [msg('Drizzle'), msg('Downpour')] },
  { id: 'thunder', label: msg('Distant thunder'), group: msg('Nature'), tone: [msg('Rare'), msg('Frequent')] },
  { id: 'wind', label: msg('Wind'), group: msg('Nature'), tone: [msg('Breeze'), msg('Gale')] },
  { id: 'waves', label: msg('Sea waves'), group: msg('Nature'), tone: [msg('Calm'), msg('Rough')] },
  { id: 'stream', label: msg('Stream'), group: msg('Nature'), tone: [msg('Trickle'), msg('Rapids')] },
  { id: 'birds', label: msg('Birds'), group: msg('Nature'), tone: [msg('Few'), msg('Many')] },
  { id: 'night', label: msg('Night crickets'), group: msg('Nature'), tone: [msg('Few'), msg('Many')] },
  { id: 'chimes', label: msg('Wind chimes'), group: msg('Nature'), tone: [msg('Rare'), msg('Frequent')] },
  { id: 'fire', label: msg('Fireplace'), group: msg('Indoors'), tone: [msg('Embers'), msg('Roaring')] },
  { id: 'cat', label: msg('Purring cat'), group: msg('Indoors'), tone: [msg('Asleep'), msg('Happy')] },
  { id: 'train', label: msg('Night train'), group: msg('Indoors'), tone: [msg('Slow'), msg('Fast')] },
  { id: 'clock', label: msg('Old clock'), group: msg('Indoors') },
  { id: 'vinyl', label: msg('Old record'), group: msg('Indoors'), tone: [msg('Clean'), msg('Dusty')] },
  { id: 'brown', label: msg('Brown noise'), group: msg('Noise') },
  { id: 'green', label: msg('Green noise'), group: msg('Noise') },
  { id: 'pink', label: msg('Pink noise'), group: msg('Noise') },
  { id: 'white', label: msg('White noise'), group: msg('Noise') },
]

const off = (volume = 0.5, tone = 0.5): LayerState => ({ on: false, volume, tone })

export const DEFAULT_AMBIENCE: AmbienceSettings = {
  master: 0.6,
  space: 0.5,
  drift: true,
  soundscape: { on: false, mode: 'read', ensemble: 'auto', volume: 0.7, energy: 0.45, warmth: 0.5, adaptToTime: true, reactToReading: true },
  layers: {
    rain: off(0.55, 0.4),
    thunder: off(0.35, 0.3),
    wind: off(0.35, 0.3),
    waves: off(0.5, 0.4),
    stream: off(0.45, 0.4),
    birds: off(0.4, 0.4),
    night: off(0.35, 0.4),
    chimes: off(0.35, 0.3),
    fire: off(0.6, 0.5),
    cat: off(0.45, 0.4),
    train: off(0.45, 0.4),
    clock: off(0.25),
    vinyl: off(0.3, 0.3),
    brown: off(0.45),
    green: off(0.4),
    pink: off(0.35),
    white: off(0.25),
  },
  music: { on: false, volume: 0.6, shuffle: true, turns: false },
  autoStart: false,
  pageTurn: false,
  pageTurnVolume: 0.5,
  timerMinutes: 0,
  scenes: [],
}

const scape = (mode: Mode, ensemble: Ensemble, volume: number, energy: number, warmth: number) => ({ mode, ensemble, volume, energy, warmth })

export const BUILT_IN_SCENES: Scene[] = [
  { id: 'reading-room', name: msg('Reading room'), soundscape: scape('read', 'auto', 0.7, 0.45, 0.5), layers: {} },
  { id: 'rainy-library', name: msg('Rainy library'), soundscape: scape('read', 'piano', 0.55, 0.35, 0.4), layers: { rain: { volume: 0.55, tone: 0.4 }, thunder: { volume: 0.25, tone: 0.2 } } },
  { id: 'cabin', name: msg('Cabin by the fire'), soundscape: scape('relax', 'guitar', 0.45, 0.3, 0.35), layers: { fire: { volume: 0.65, tone: 0.5 }, wind: { volume: 0.25, tone: 0.3 } } },
  { id: 'seaside', name: msg('Seaside'), soundscape: scape('relax', 'harp', 0.5, 0.4, 0.65), layers: { waves: { volume: 0.6, tone: 0.4 } } },
  { id: 'forest', name: msg('Forest path'), soundscape: scape('read', 'guitar', 0.5, 0.45, 0.6), layers: { birds: { volume: 0.4, tone: 0.45 }, stream: { volume: 0.35, tone: 0.3 }, wind: { volume: 0.15, tone: 0.2 } } },
  { id: 'night-train', name: msg('Night train'), soundscape: scape('sleep', 'electric', 0.5, 0.35, 0.4), layers: { train: { volume: 0.5, tone: 0.4 }, rain: { volume: 0.25, tone: 0.3 } } },
  { id: 'sofa', name: msg('Sofa and cat'), soundscape: scape('read', 'piano', 0.5, 0.35, 0.4), layers: { cat: { volume: 0.45, tone: 0.5 }, vinyl: { volume: 0.3, tone: 0.3 } } },
  { id: 'temple', name: msg('Quiet temple'), soundscape: scape('relax', 'strings', 0.55, 0.25, 0.4), layers: { chimes: { volume: 0.35, tone: 0.35 }, wind: { volume: 0.2, tone: 0.15 } } },
  { id: 'deep-focus', name: msg('Deep focus'), soundscape: scape('focus', 'electric', 0.6, 0.5, 0.5), layers: { brown: { volume: 0.3, tone: 0.5 } } },
  { id: 'abandoned', name: msg('Abandoned place'), soundscape: scape('sleep', 'glow', 0.7, 0.15, 0.05), layers: { wind: { volume: 0.3, tone: 0.15 }, brown: { volume: 0.25, tone: 0.2 } } },
  { id: 'night-reading', name: msg('Night reading'), soundscape: scape('sleep', 'electric', 0.6, 0.25, 0.25), layers: { night: { volume: 0.3, tone: 0.4 } } },
]

/** Built-in scenes speak the language of the app; saved ones keep their name. */
export const sceneName = (s: Scene) => (BUILT_IN_SCENES.some((b) => b.id === s.id) ? tr(s.name) : s.name)

const modes = MODES.map((m) => m.id)
const ensembles = ENSEMBLES.map((e) => e.id)
const clamp01 = (n: unknown, d: number) => (typeof n === 'number' && Number.isFinite(n) ? Math.min(1, Math.max(0, n)) : d)
const ids = LAYERS.map((l) => l.id)

/** Stored values may be missing, old or hand-edited. */
export function normalizeAmbience(raw: unknown): AmbienceSettings {
  const r = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>
  const d = DEFAULT_AMBIENCE
  const rawLayers = (r.layers && typeof r.layers === 'object' ? r.layers : {}) as Record<string, Record<string, unknown>>
  const layers = Object.fromEntries(
    ids.map((id) => {
      const l = rawLayers[id] ?? {}
      const def = d.layers[id]
      return [id, { on: typeof l.on === 'boolean' ? l.on : def.on, volume: clamp01(l.volume, def.volume), tone: clamp01(l.tone, def.tone) }]
    }),
  ) as Record<LayerId, LayerState>
  const scenes = (Array.isArray(r.scenes) ? r.scenes : [])
    .filter((s): s is Record<string, unknown> => !!s && typeof s === 'object')
    .filter((s) => typeof s.id === 'string' && typeof s.name === 'string' && s.name.trim())
    .slice(0, 50)
    .map((s) => ({
      id: s.id as string,
      name: (s.name as string).trim().slice(0, 60),
      ...(s.soundscape && typeof s.soundscape === 'object'
        ? (() => {
            const sc = s.soundscape as Record<string, unknown>
            return {
              soundscape: {
                mode: modes.includes(sc.mode as Mode) ? (sc.mode as Mode) : 'read',
                ...(ensembles.includes(sc.ensemble as Ensemble) ? { ensemble: sc.ensemble as Ensemble } : {}),
                volume: clamp01(sc.volume, 0.6),
                energy: clamp01(sc.energy, 0.45),
                warmth: clamp01(sc.warmth, 0.5),
              },
            }
          })()
        : {}),
      layers: Object.fromEntries(
        Object.entries((s.layers ?? {}) as Record<string, Record<string, unknown>>)
          .filter(([id]) => ids.includes(id as LayerId))
          .map(([id, l]) => [id, { volume: clamp01(l?.volume, 0.5), tone: clamp01(l?.tone, 0.5) }]),
      ),
    }))
  const rs = (r.soundscape && typeof r.soundscape === 'object' ? r.soundscape : {}) as Record<string, unknown>
  const ds = d.soundscape
  const soundscape: SoundscapeState = {
    on: typeof rs.on === 'boolean' ? rs.on : ds.on,
    mode: modes.includes(rs.mode as Mode) ? (rs.mode as Mode) : ds.mode,
    ensemble: ensembles.includes(rs.ensemble as Ensemble) ? (rs.ensemble as Ensemble) : ds.ensemble,
    volume: clamp01(rs.volume, ds.volume),
    energy: clamp01(rs.energy, ds.energy),
    warmth: clamp01(rs.warmth, ds.warmth),
    adaptToTime: typeof rs.adaptToTime === 'boolean' ? rs.adaptToTime : ds.adaptToTime,
    reactToReading: typeof rs.reactToReading === 'boolean' ? rs.reactToReading : ds.reactToReading,
  }
  return {
    master: clamp01(r.master, d.master),
    space: clamp01(r.space, d.space),
    drift: typeof r.drift === 'boolean' ? r.drift : d.drift,
    soundscape,
    layers,
    autoStart: typeof r.autoStart === 'boolean' ? r.autoStart : d.autoStart,
    pageTurn: typeof r.pageTurn === 'boolean' ? r.pageTurn : d.pageTurn,
    pageTurnVolume: clamp01(r.pageTurnVolume, d.pageTurnVolume),
    timerMinutes: typeof r.timerMinutes === 'number' && [0, 15, 30, 45, 60, 90, 120].includes(r.timerMinutes) ? r.timerMinutes : 0,
    scenes,
    music: (() => {
      const m = (r.music && typeof r.music === 'object' ? r.music : {}) as Record<string, unknown>
      return {
        on: typeof m.on === 'boolean' ? m.on : d.music.on,
        volume: clamp01(m.volume, d.music.volume),
        shuffle: typeof m.shuffle === 'boolean' ? m.shuffle : d.music.shuffle,
        turns: typeof m.turns === 'boolean' ? m.turns : d.music.turns,
      }
    })(),
  }
}

/** Turns a scene on: its sounds play at its levels, everything else stops. */
export function applyScene(s: AmbienceSettings, scene: Scene): AmbienceSettings {
  const layers = { ...s.layers }
  for (const id of ids) {
    const l = scene.layers[id]
    layers[id] = l ? { on: true, volume: l.volume, tone: l.tone } : { ...layers[id], on: false }
  }
  const soundscape = scene.soundscape ? { ...s.soundscape, ...scene.soundscape, on: true } : { ...s.soundscape, on: false }
  return { ...s, soundscape, layers }
}

/** The current mix as a scene, for "Save mix". */
export function sceneFromMix(s: AmbienceSettings, name: string, id: string): Scene {
  const layers: Scene['layers'] = {}
  for (const l of LAYERS) if (s.layers[l.id].on) layers[l.id] = { volume: s.layers[l.id].volume, tone: s.layers[l.id].tone }
  const { on, mode, ensemble, volume, energy, warmth } = s.soundscape
  return { id, name: name.trim(), ...(on ? { soundscape: { mode, ensemble, volume, energy, warmth } } : {}), layers }
}

/** The scene matching the current mix, if any (to highlight it). */
export function activeScene(s: AmbienceSettings, scenes: Scene[]): Scene | undefined {
  const close = (a: number, b: number) => Math.abs(a - b) < 0.02
  const sameScape = (scene: Scene) => {
    const want = scene.soundscape
    const have = s.soundscape
    if (!want) return !have.on
    return have.on && have.mode === want.mode && (!want.ensemble || have.ensemble === want.ensemble) && close(have.volume, want.volume) && close(have.energy, want.energy) && close(have.warmth, want.warmth)
  }
  return scenes.find(
    (scene) =>
      (Object.keys(scene.layers).length > 0 || !!scene.soundscape) &&
      sameScape(scene) &&
      ids.every((id) => {
        const want = scene.layers[id]
        const have = s.layers[id]
        return want ? have.on && close(have.volume, want.volume) && close(have.tone, want.tone) : !have.on
      }),
  )
}

/** Sounds that go well together, for a mix made at random. */
const PLACES: LayerId[][] = [
  ['rain', 'thunder', 'fire'], ['rain', 'train'], ['rain', 'cat', 'clock'], ['birds', 'stream', 'wind'], ['waves', 'wind'],
  ['night', 'stream'], ['night', 'fire'], ['fire', 'cat', 'vinyl'], ['chimes', 'birds'], ['wind', 'chimes'], ['vinyl', 'clock'], ['brown', 'rain'],
]

/** A mix no one has made: a mood, some players and a place. */
export function surprise(s: AmbienceSettings, random: () => number): AmbienceSettings {
  const pick = <T>(list: readonly T[]) => list[Math.floor(random() * list.length)]
  const some = (a: number, b: number) => Math.round((a + random() * (b - a)) * 100) / 100
  const place = pick(PLACES)
  const extra = place.slice(1).filter(() => random() < 0.6)
  const layers: Scene['layers'] = {}
  for (const id of [place[0], ...extra]) layers[id] = { volume: id === place[0] ? some(0.35, 0.6) : some(0.2, 0.4), tone: some(0.2, 0.6) }
  const soundscape = { mode: pick(modes), ensemble: pick(ensembles.filter((e) => e !== 'auto' && e !== s.soundscape.ensemble)), volume: some(0.45, 0.65), energy: some(0.2, 0.6), warmth: some(0.3, 0.65) }
  return applyScene(s, { id: '', name: '', soundscape, layers })
}

/** Something would make a sound. */
export const anyLayerOn = (s: AmbienceSettings) => s.soundscape.on || s.music.on || ids.some((id) => s.layers[id].on)
