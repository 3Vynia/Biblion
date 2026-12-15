// Web Audio engine for the ambience: the band (or the glow, made of plain
// waves), the sounds of places, made live, and the user's music, into one
// limited output.

import { chordNotes, melodyNote, midiToHz, nextChord, scapeParams, type ScapeParams } from './composer'
import { noiseSamples, rng, type NoiseColor } from './noise'
import { Band, type LoadInstrument } from './player'
import { Songs, type LoadPiece, type Song } from './songs'
import type { Playing } from './band'
import type { AmbienceSettings, LayerId, LayerState, SoundscapeState } from './settings'

const FADE = 1.2 // seconds for volume changes
const random = rng(Date.now() % 2 ** 31)
const between = (a: number, b: number) => a + random() * (b - a)

/** A stereo noise buffer that loops seamlessly enough (different seeds per side). */
function noiseBuffer(ctx: BaseAudioContext, color: NoiseColor, seconds = 6): AudioBuffer {
  const length = Math.floor(ctx.sampleRate * seconds)
  const buffer = ctx.createBuffer(2, length, ctx.sampleRate)
  for (let ch = 0; ch < 2; ch++) {
    const data = noiseSamples(color, length, Math.floor(random() * 1e9))
    // Short crossfade at the loop point to avoid a click.
    const fade = Math.floor(ctx.sampleRate * 0.05)
    for (let i = 0; i < fade; i++) {
      const t = i / fade
      data[i] = data[i] * t + data[length - fade + i] * (1 - t)
    }
    buffer.copyToChannel(data, ch)
  }
  return buffer
}

function loop(ctx: BaseAudioContext, buffer: AudioBuffer): AudioBufferSourceNode {
  const src = ctx.createBufferSource()
  src.buffer = buffer
  src.loop = true
  src.loopEnd = buffer.duration - 0.05
  src.start(0, random() * buffer.duration)
  return src
}

/** A Schroeder allpass: smears one click into many, without colouring it. */
function smear(ctx: BaseAudioContext, input: AudioNode, seconds: number, g = 0.62): AudioNode {
  const [sum, back, ahead, out] = [ctx.createGain(), ctx.createGain(), ctx.createGain(), ctx.createGain()]
  const delay = ctx.createDelay(0.1)
  delay.delayTime.value = seconds
  back.gain.value = g
  ahead.gain.value = -g
  input.connect(sum).connect(delay).connect(back).connect(sum)
  sum.connect(ahead).connect(out)
  delay.connect(out)
  return out
}

/**
 * A wide, warm hall, where the high sounds die first: sixteen echoes that
 * feed each other, each a little darker every time round. It sounds like
 * the recorded room it replaces (measured: how long each band lasts, how
 * dense and how wide), for a fifth of the work.
 */
function hall(ctx: BaseAudioContext, seconds = 4.2): { input: AudioNode; output: AudioNode } {
  const input = ctx.createGain()
  const output = ctx.createGain()
  // Brings it to the loudness of the room it replaces.
  output.gain.value = 0.227
  const split = ctx.createChannelSplitter(2)
  const merge = ctx.createChannelMerger(2)
  input.connect(split)
  merge.connect(output)
  const sides = [0, 1].map((ch) => {
    let node: AudioNode = ctx.createGain()
    split.connect(node, ch)
    const wait = ctx.createDelay(0.1)
    wait.delayTime.value = 0.02
    node = node.connect(wait)
    for (const s of [0.0047, 0.0061, 0.0083, 0.0109]) node = smear(ctx, node, s * (ch ? 1.07 : 1))
    return node
  })
  // Their lengths share nothing, so that no note rings in them.
  const LENGTHS = [1031, 1123, 1217, 1307, 1409, 1523, 1637, 1753, 1871, 1993, 2131, 2273, 2411, 2557, 2719, 2887]
  const mixed = ctx.createGain()
  mixed.gain.value = -2 / LENGTHS.length
  // Slow wobbles keep it from sounding like metal.
  const wobble = [0.13, 0.21].map((hz) => {
    const o = ctx.createOscillator()
    o.frequency.value = hz
    o.start()
    return o
  })
  LENGTHS.forEach((n, i) => {
    const long = n / 44_100
    const [into, keep, depth] = [ctx.createGain(), ctx.createGain(), ctx.createGain()]
    const delay = ctx.createDelay(1)
    delay.delayTime.value = long
    depth.gain.value = 0.0004
    wobble[i % 2].connect(depth).connect(delay.delayTime)
    const dark = ctx.createBiquadFilter()
    dark.type = 'lowpass'
    dark.frequency.value = 8000
    // In dB: no bump at the cutoff, or it would grow at each turn.
    dark.Q.value = -6
    keep.gain.value = 10 ** ((-3 * long) / seconds)
    sides[i % 2].connect(into)
    into.connect(delay).connect(dark).connect(keep)
    keep.connect(into)
    keep.connect(mixed)
    mixed.connect(into)
    keep.connect(merge, 0, i % 2)
  })
  return { input, output }
}

/** Repeats `fn` at random intervals until stopped. */
class Timers {
  #ids = new Set<ReturnType<typeof setTimeout>>()
  every(min: number, max: number, fn: () => void) {
    const tick = () => {
      fn()
      this.after(between(min, max), tick)
    }
    this.after(between(min, max), tick)
  }
  after(seconds: number, fn: () => void) {
    const id = setTimeout(() => {
      this.#ids.delete(id)
      fn()
    }, seconds * 1000)
    this.#ids.add(id)
  }
  clear() {
    this.#ids.forEach(clearTimeout)
    this.#ids.clear()
  }
}

interface Context {
  ctx: AudioContext
  out: AudioNode
  reverb: AudioNode
  noise: Record<NoiseColor, AudioBuffer>
}

/** Plays one short burst of a noise buffer through a filter, with an envelope. */
function burst(
  c: Context,
  dest: AudioNode,
  opts: { at?: number; color?: NoiseColor; type: BiquadFilterType; freq: number; q?: number; gain: number; attack: number; decay: number; pan?: number; sweepTo?: number },
) {
  const { ctx } = c
  const t = ctx.currentTime + 0.01 + (opts.at ?? 0)
  const src = ctx.createBufferSource()
  src.buffer = c.noise[opts.color ?? 'white']
  const filter = ctx.createBiquadFilter()
  filter.type = opts.type
  filter.frequency.setValueAtTime(opts.freq, t)
  if (opts.sweepTo) filter.frequency.exponentialRampToValueAtTime(opts.sweepTo, t + opts.attack + opts.decay)
  filter.Q.value = opts.q ?? 1
  const env = ctx.createGain()
  env.gain.setValueAtTime(0.0001, t)
  env.gain.exponentialRampToValueAtTime(opts.gain, t + opts.attack)
  env.gain.exponentialRampToValueAtTime(0.0001, t + opts.attack + opts.decay)
  const pan = ctx.createStereoPanner()
  pan.pan.value = opts.pan ?? 0
  src.connect(filter).connect(env).connect(pan).connect(dest)
  src.start(t, random() * 4)
  src.stop(t + opts.attack + opts.decay + 0.05)
}

// ───────────────────────────── Soundscape ─────────────────────────────

class Soundscape {
  #c: Context
  #bus: GainNode
  #padFilter: BiquadFilterNode
  #melodyBus: GainNode
  #reverbSend: GainNode
  #air: AudioBufferSourceNode
  #airGain: GainNode
  #airFilter: BiquadFilterNode
  #timers = new Timers()
  #voices: { stop: (at: number) => void }[] = []
  #chord = 0
  #params: ScapeParams
  #state: SoundscapeState
  #lastActivity = Date.now()

  constructor(c: Context, state: SoundscapeState) {
    this.#c = c
    this.#state = state
    this.#params = scapeParams(state, new Date().getHours())
    const { ctx } = c
    this.#bus = ctx.createGain()
    this.#bus.gain.value = 0.0001
    this.#bus.connect(c.out)
    this.#padFilter = ctx.createBiquadFilter()
    this.#padFilter.type = 'lowpass'
    this.#padFilter.Q.value = 0.4
    this.#padFilter.connect(this.#bus)
    this.#melodyBus = ctx.createGain()
    this.#melodyBus.gain.value = 0.55
    this.#melodyBus.connect(this.#bus)
    this.#reverbSend = ctx.createGain()
    this.#melodyBus.connect(this.#reverbSend)
    this.#padFilter.connect(this.#reverbSend)
    this.#reverbSend.connect(c.reverb)
    // Air: a faint breathing texture under everything.
    this.#airFilter = ctx.createBiquadFilter()
    this.#airFilter.type = 'bandpass'
    this.#airFilter.Q.value = 0.7
    this.#airGain = ctx.createGain()
    this.#airGain.gain.value = 0.02
    this.#air = loop(ctx, c.noise.pink)
    this.#air.connect(this.#airFilter).connect(this.#airGain).connect(this.#bus)
    this.#applyParams(true)
    this.#playChord()
    this.#scheduleMelody()
    this.#timers.every(5, 9, () => {
      const t = ctx.currentTime
      this.#airFilter.frequency.setTargetAtTime(between(500, 1800), t, 3)
      this.#airGain.gain.setTargetAtTime(between(0.01, 0.035), t, 3)
    })
    if (this.#params.pulse) this.#schedulePulse()
    // The hour changes slowly: re-read it every few minutes.
    this.#timers.every(240, 300, () => this.update(this.#state))
  }

  get running() {
    return true
  }

  #applyParams(immediate = false) {
    const t = this.#c.ctx.currentTime
    this.#padFilter.frequency.setTargetAtTime(this.#params.padCutoff, t, immediate ? 0.01 : 4)
    this.#reverbSend.gain.setTargetAtTime(this.#params.reverb, t, immediate ? 0.01 : 2)
    this.#bus.gain.setTargetAtTime(Math.max(0.0001, this.#state.volume * 0.24), t, immediate ? 1.5 : FADE)
  }

  update(state: SoundscapeState) {
    const modeChanged = state.mode !== this.#state.mode
    this.#state = state
    this.#params = scapeParams(state, new Date().getHours())
    this.#applyParams()
    if (modeChanged) this.#playChord()
  }

  /** A page turned: answer with one soft note in the harmony. */
  react() {
    this.#lastActivity = Date.now()
    if (this.#state.reactToReading) this.#bell(0.45)
  }

  #playChord() {
    const { ctx } = this.#c
    const now = ctx.currentTime
    this.#voices.forEach((v) => v.stop(now))
    this.#chord = nextChord(this.#params.mode, this.#chord, random)
    const notes = chordNotes(this.#params.mode, this.#chord)
    this.#voices = notes.map((m, i) => this.#padVoice(midiToHz(m), i === 0 ? 0.22 : 0.13, (i - 1.5) * 0.35))
    this.#timers.after(this.#params.chordSeconds * between(0.85, 1.15), () => this.#playChord())
  }

  #padVoice(freq: number, level: number, pan: number) {
    const { ctx } = this.#c
    const t = ctx.currentTime
    const env = ctx.createGain()
    env.gain.setValueAtTime(0.0001, t)
    env.gain.linearRampToValueAtTime(level, t + between(5, 8))
    const panner = ctx.createStereoPanner()
    panner.pan.value = pan
    env.connect(panner).connect(this.#padFilter)
    const oscs = (['sine', 'triangle'] as OscillatorType[]).map((type, k) => {
      const o = ctx.createOscillator()
      o.type = type
      o.frequency.value = freq * (k ? 1.0035 : 1)
      const g = ctx.createGain()
      g.gain.value = k ? 0.35 : 1
      // Slow vibrato-free drift keeps the pad alive.
      const lfo = ctx.createOscillator()
      lfo.frequency.value = between(0.03, 0.08)
      const depth = ctx.createGain()
      depth.gain.value = freq * 0.0015
      lfo.connect(depth).connect(o.frequency)
      lfo.start(t)
      o.connect(g).connect(env)
      o.start(t)
      return [o, lfo]
    })
    return {
      stop: (at: number) => {
        env.gain.cancelScheduledValues(at)
        env.gain.setValueAtTime(env.gain.value, at)
        env.gain.linearRampToValueAtTime(0.0001, at + 8)
        oscs.flat().forEach((o) => o.stop(at + 8.2))
      },
    }
  }

  #scheduleMelody() {
    const step = () => {
      // Quiet down after a few minutes without page turns.
      const idle = (Date.now() - this.#lastActivity) / 60000
      const damp = this.#state.reactToReading && idle > 3 ? 0.4 : 1
      const perSecond = (this.#params.notesPerMinute / 60) * damp
      if (random() < perSecond * 0.5) this.#bell(between(0.5, 0.9))
      this.#timers.after(0.5, step)
    }
    this.#timers.after(between(1, 3), step)
  }

  #bell(strength: number) {
    const { ctx } = this.#c
    const t = ctx.currentTime + 0.02
    const freq = midiToHz(melodyNote(this.#params.mode, this.#chord, random, this.#state.warmth))
    const decay = between(3, 6) * (1.3 - this.#state.energy * 0.5)
    const env = ctx.createGain()
    env.gain.setValueAtTime(0.0001, t)
    env.gain.exponentialRampToValueAtTime(0.09 * strength, t + 0.015)
    env.gain.exponentialRampToValueAtTime(0.0001, t + decay)
    const tone = ctx.createBiquadFilter()
    tone.type = 'lowpass'
    tone.frequency.value = 900 + this.#state.warmth * 3500
    const pan = ctx.createStereoPanner()
    pan.pan.value = between(-0.6, 0.6)
    env.connect(tone).connect(pan).connect(this.#melodyBus)
    for (const [ratio, level] of [[1, 1], [2, 0.28], [3.01, 0.08]] as const) {
      const o = ctx.createOscillator()
      o.type = 'sine'
      o.frequency.value = freq * ratio
      const g = ctx.createGain()
      g.gain.value = level
      o.connect(g).connect(env)
      o.start(t)
      o.stop(t + decay + 0.1)
    }
  }

  #schedulePulse() {
    const beat = () => {
      if (!this.#params.pulse) return
      const { ctx } = this.#c
      const t = ctx.currentTime + 0.02
      const o = ctx.createOscillator()
      o.frequency.value = midiToHz(this.#params.mode.root - 12)
      const env = ctx.createGain()
      env.gain.setValueAtTime(0.0001, t)
      env.gain.exponentialRampToValueAtTime(0.07 * (0.5 + this.#state.energy), t + 0.04)
      env.gain.exponentialRampToValueAtTime(0.0001, t + 0.6)
      o.connect(env).connect(this.#bus)
      o.start(t)
      o.stop(t + 0.7)
      this.#timers.after(60 / this.#params.pulse, beat)
    }
    this.#timers.after(2, beat)
  }

  stop() {
    const { ctx } = this.#c
    const t = ctx.currentTime
    this.#timers.clear()
    this.#bus.gain.cancelScheduledValues(t)
    this.#bus.gain.setTargetAtTime(0.0001, t, 0.8)
    this.#voices.forEach((v) => v.stop(t))
    setTimeout(() => {
      this.#air.stop()
      this.#bus.disconnect()
      this.#reverbSend.disconnect()
    }, 9000)
  }
}

// ───────────────────────────── Textures ─────────────────────────────

/** Brings every sound to a similar loudness (measured). */
const LOUDER: Partial<Record<LayerId, number>> = { birds: 4, chimes: 2.6, vinyl: 2.6, stream: 2.1, night: 2, wind: 1.6, cat: 1.4, rain: 1.2 }

/** One optional sound layer; `tone` (0 – 1) sets its character. */
class Texture {
  #c: Context
  #gain: GainNode
  #louder: number
  #timers = new Timers()
  #sources: AudioScheduledSourceNode[] = []
  #tone: number
  #retone: ((tone: number) => void) | null = null
  /** Comes and goes slowly, when the sounds are let live. */
  #sway: GainNode
  #drift: boolean
  #send: GainNode | null = null

  constructor(c: Context, id: LayerId, state: LayerState, drift: boolean) {
    this.#c = c
    this.#tone = state.tone
    this.#gain = c.ctx.createGain()
    this.#gain.gain.value = 0.0001
    this.#sway = c.ctx.createGain()
    this.#gain.connect(this.#sway).connect(c.out)
    this.#drift = drift
    this.#louder = LOUDER[id] ?? 1
    this.#build(id)
    this.update(state, drift)
    this.#timers.every(9, 20, () => {
      if (this.#drift) this.#sway.gain.setTargetAtTime(between(0.6, 1.12), c.ctx.currentTime, between(3, 7))
    })
  }

  /** Also heard in the hall: for what is far away. */
  #far(level: number) {
    this.#send = this.#c.ctx.createGain()
    this.#send.gain.value = level
    this.#sway.connect(this.#send).connect(this.#c.reverb)
  }

  update(state: LayerState, drift: boolean) {
    if (this.#drift && !drift) this.#sway.gain.setTargetAtTime(1, this.#c.ctx.currentTime, 1)
    this.#drift = drift
    this.#tone = state.tone
    this.#retone?.(state.tone)
    this.#gain.gain.setTargetAtTime(Math.max(0.0001, state.volume * this.#louder), this.#c.ctx.currentTime, FADE)
  }

  /** One short clear sound, which may slide to another height. */
  #ping(o: { at?: number; freq: number; to?: number; gain: number; attack: number; decay: number; pan: number }) {
    const { ctx } = this.#c
    const start = ctx.currentTime + 0.01 + (o.at ?? 0)
    const end = start + o.attack + o.decay
    const osc = ctx.createOscillator()
    osc.frequency.setValueAtTime(o.freq, start)
    if (o.to) osc.frequency.exponentialRampToValueAtTime(o.to, end)
    const env = ctx.createGain()
    env.gain.setValueAtTime(0.0001, start)
    env.gain.exponentialRampToValueAtTime(o.gain, start + o.attack)
    env.gain.exponentialRampToValueAtTime(0.0001, end)
    const pan = ctx.createStereoPanner()
    pan.pan.value = o.pan
    osc.connect(env).connect(pan).connect(this.#gain)
    osc.start(start)
    osc.stop(end + 0.02)
  }

  #noise(color: NoiseColor, filters: [BiquadFilterType, number, number?][], level: number): { gain: GainNode; filters: BiquadFilterNode[] } {
    const { ctx } = this.#c
    const src = loop(ctx, this.#c.noise[color])
    this.#sources.push(src)
    let node: AudioNode = src
    const nodes = filters.map(([type, freq, q]) => {
      const f = ctx.createBiquadFilter()
      f.type = type
      f.frequency.value = freq
      f.Q.value = q ?? 0.7
      node.connect(f)
      node = f
      return f
    })
    const gain = ctx.createGain()
    gain.gain.value = level
    node.connect(gain).connect(this.#gain)
    return { gain, filters: nodes }
  }

  #build(id: LayerId) {
    const c = this.#c
    const t = () => this.#tone
    switch (id) {
      case 'brown':
      case 'pink':
      case 'white':
        this.#noise(id, [['lowpass', id === 'white' ? 9000 : 6000]], id === 'white' ? 0.18 : 0.45)
        break
      case 'green': {
        // The middle of the sea: no rumble and no hiss.
        this.#noise('pink', [['highpass', 180, 0.5], ['lowpass', 1400, 0.5]], 0.8)
        break
      }
      case 'stream': {
        const bed = this.#noise('pink', [['highpass', 500], ['lowpass', 2600]], 0.22)
        this.#retone = (tone) => {
          bed.filters[1].frequency.setTargetAtTime(1800 + tone * 3500, c.ctx.currentTime, 1)
          bed.gain.gain.setTargetAtTime(0.1 + tone * 0.3, c.ctx.currentTime, 1)
        }
        // Bubbles: each one rings higher as it closes.
        this.#timers.every(0.02, 0.16, () => {
          if (random() > 0.45 + t() * 0.5) return
          const freq = between(380, 1500)
          this.#ping({ freq, to: freq * between(1.15, 1.7), gain: between(0.015, 0.06), attack: 0.004, decay: between(0.03, 0.11), pan: between(-0.8, 0.8) })
        })
        break
      }
      case 'birds': {
        this.#far(0.5)
        // A few birds, each with its own song and its own tree.
        const birds = Array.from({ length: 5 }, () => ({
          freq: between(2100, 4600),
          pan: between(-0.9, 0.9),
          far: between(0.35, 1),
          song: Array.from({ length: 2 + Math.floor(random() * 5) }, () => ({ step: between(0.82, 1.3), slide: between(0.75, 1.35), long: between(0.05, 0.16), wait: between(0.02, 0.12) })),
        }))
        this.#timers.every(0.8, 4.5, () => {
          if (random() > 0.35 + t() * 0.6) return
          const bird = birds[Math.floor(random() * (1 + Math.round(t() * 4)))]
          let at = 0
          const times = random() < 0.35 ? 2 : 1
          for (let k = 0; k < times; k++)
            for (const n of bird.song) {
              const freq = Math.min(6500, bird.freq * n.step)
              this.#ping({ at, freq, to: freq * n.slide, gain: 0.05 * bird.far * between(0.7, 1), attack: n.long * 0.3, decay: n.long * 0.9, pan: bird.pan })
              at += n.long * 1.2 + n.wait
            }
        })
        break
      }
      case 'chimes': {
        this.#far(0.9)
        const tubes = [0, 2, 4, 7, 9, 12].map((d) => 740 * 2 ** (d / 12))
        this.#timers.every(2.5, 9, () => {
          if (random() > 0.4 + t() * 0.55) return
          // A breath of wind touches some of them.
          const hits = 1 + Math.floor(random() * (2 + t() * 5))
          let at = 0
          for (let i = 0; i < hits; i++) {
            const freq = tubes[Math.floor(random() * tubes.length)]
            const gain = between(0.015, 0.05)
            const pan = between(-0.6, 0.6)
            for (const [k, level, long] of [[1, 1, 4.5], [2.76, 0.4, 2.2], [5.4, 0.15, 0.9]]) this.#ping({ at, freq: freq * k, gain: gain * level, attack: 0.002, decay: long * between(0.8, 1.2), pan })
            at += between(0.07, 0.5)
          }
        })
        break
      }
      case 'cat': {
        // The throat beats some 25 times a second, in and out with each breath.
        const purr = this.#noise('brown', [['lowpass', 420, 0.6], ['highpass', 45, 0.5]], 0)
        const beat = c.ctx.createOscillator()
        beat.type = 'triangle'
        beat.frequency.value = 25
        const depth = c.ctx.createGain()
        depth.gain.value = 0
        beat.connect(depth).connect(purr.gain.gain)
        beat.start()
        this.#sources.push(beat)
        let into = false
        const breathe = () => {
          into = !into
          const now = c.ctx.currentTime
          const long = between(1.15, 1.5) * (1.25 - t() * 0.4)
          const level = (into ? 0.42 : 0.62) * (0.6 + t() * 0.6)
          beat.frequency.setTargetAtTime(into ? 27 : 23.5, now, 0.08)
          for (const [param, v] of [[purr.gain.gain, level * 0.55], [depth.gain, level * 0.5]] as const) {
            param.setTargetAtTime(v, now, 0.16)
            param.setTargetAtTime(v * 0.12, now + long * 0.8, 0.07)
          }
          this.#timers.after(long, breathe)
        }
        breathe()
        break
      }
      case 'train': {
        this.#far(0.12)
        const roll = this.#noise('brown', [['lowpass', 260], ['highpass', 35]], 0.55)
        const air = this.#noise('pink', [['bandpass', 900, 0.5]], 0.04)
        this.#retone = (tone) => {
          roll.filters[0].frequency.setTargetAtTime(200 + tone * 260, c.ctx.currentTime, 2)
          air.gain.gain.setTargetAtTime(0.02 + tone * 0.07, c.ctx.currentTime, 2)
        }
        // Two axles over each joint of the rails, and the next carriage.
        const joint = () => {
          const apart = 0.2 - t() * 0.09
          for (const [at, level] of [[0, 1], [apart, 0.8], [apart * 3.4, 0.45], [apart * 4.4, 0.35]]) {
            burst(c, this.#gain, { at, color: 'brown', type: 'bandpass', freq: 130, q: 1.2, gain: 0.5 * level, attack: 0.004, decay: 0.11, pan: -0.1 })
            burst(c, this.#gain, { at, type: 'bandpass', freq: between(900, 1300), q: 2, gain: 0.05 * level, attack: 0.002, decay: 0.035, pan: 0.1 })
          }
          this.#timers.after((1.9 - t() * 0.95) * between(0.985, 1.015), joint)
        }
        joint()
        break
      }
      case 'vinyl': {
        const hiss = this.#noise('pink', [['highpass', 900], ['lowpass', 7000]], 0.025)
        this.#noise('brown', [['lowpass', 70]], 0.12)
        this.#retone = (tone) => hiss.gain.gain.setTargetAtTime(0.015 + tone * 0.035, c.ctx.currentTime, 1)
        this.#timers.every(0.03, 0.4, () => {
          if (random() > 0.25 + t() * 0.65) return
          const big = random() < 0.05
          burst(c, this.#gain, { type: 'bandpass', freq: between(big ? 700 : 2000, big ? 1500 : 6500), q: 1.2, gain: big ? between(0.1, 0.2) : between(0.015, 0.08), attack: 0.0006, decay: big ? 0.02 : between(0.002, 0.007), pan: between(-0.4, 0.4) })
        })
        break
      }
      case 'rain': {
        const bed = this.#noise('pink', [['highpass', 400], ['lowpass', 4000]], 0.35)
        this.#retone = (tone) => {
          bed.filters[1].frequency.setTargetAtTime(2500 + tone * 5500, c.ctx.currentTime, 1)
          bed.gain.gain.setTargetAtTime(0.18 + tone * 0.35, c.ctx.currentTime, 1)
        }
        // Drops on the window.
        this.#timers.every(0.03, 0.25, () => {
          if (random() > 0.25 + t() * 0.7) return
          burst(c, this.#gain, { type: 'bandpass', freq: between(2500, 7000), q: 4, gain: between(0.05, 0.16), attack: 0.002, decay: between(0.02, 0.06), pan: between(-0.9, 0.9) })
        })
        break
      }
      case 'thunder':
        this.#timers.every(25, 90, () => {
          if (random() > 0.35 + t() * 0.6) return
          burst(c, this.#gain, { color: 'brown', type: 'lowpass', freq: between(120, 320), sweepTo: 60, q: 0.5, gain: between(0.5, 0.95), attack: between(0.3, 1.2), decay: between(4, 9), pan: between(-0.5, 0.5) })
        })
        break
      case 'wind': {
        const air = this.#noise('pink', [['bandpass', 500, 0.9]], 0.35)
        const move = () => {
          const now = c.ctx.currentTime
          air.filters[0].frequency.setTargetAtTime(between(220, 500) + t() * 700, now, 3)
          air.gain.gain.setTargetAtTime(between(0.12, 0.3) + t() * 0.35, now, 2.5)
        }
        move()
        this.#timers.every(3, 7, move)
        break
      }
      case 'waves': {
        const sea = this.#noise('pink', [['lowpass', 600]], 0.2)
        const swell = () => {
          const now = c.ctx.currentTime
          const period = between(7, 11) - t() * 2
          sea.filters[0].frequency.setTargetAtTime(900 + t() * 1500, now, period * 0.25)
          sea.gain.gain.setTargetAtTime(0.35 + t() * 0.35, now, period * 0.2)
          setTimeout(() => {
            const later = c.ctx.currentTime
            sea.filters[0].frequency.setTargetAtTime(350, later, period * 0.3)
            sea.gain.gain.setTargetAtTime(0.08, later, period * 0.3)
          }, period * 450)
          this.#timers.after(period, swell)
        }
        swell()
        break
      }
      case 'night': {
        const crickets = [0, 1, 2, 3, 4, 5].map(() => ({ freq: between(4200, 5400), pan: between(-0.9, 0.9) }))
        this.#timers.every(0.35, 1.1, () => {
          const active = 1 + Math.round(t() * 5)
          const cricket = crickets[Math.floor(random() * active)]
          const { ctx } = c
          const start = ctx.currentTime + 0.02
          const o = ctx.createOscillator()
          o.frequency.value = cricket.freq
          const env = ctx.createGain()
          env.gain.value = 0
          const pan = ctx.createStereoPanner()
          pan.pan.value = cricket.pan
          o.connect(env).connect(pan).connect(this.#gain)
          const pulses = 2 + Math.floor(random() * 3)
          for (let i = 0; i < pulses; i++) {
            const at = start + i * 0.065
            env.gain.setValueAtTime(0, at)
            env.gain.linearRampToValueAtTime(0.035, at + 0.01)
            env.gain.linearRampToValueAtTime(0, at + 0.04)
          }
          o.start(start)
          o.stop(start + pulses * 0.065 + 0.05)
        })
        break
      }
      case 'fire': {
        const roar = this.#noise('brown', [['lowpass', 500]], 0.3)
        this.#retone = (tone) => {
          roar.filters[0].frequency.setTargetAtTime(350 + tone * 600, c.ctx.currentTime, 1)
          roar.gain.gain.setTargetAtTime(0.18 + tone * 0.3, c.ctx.currentTime, 1)
        }
        this.#timers.every(0.04, 0.35, () => {
          if (random() > 0.3 + t() * 0.6) return
          const pop = random() < 0.08
          burst(c, this.#gain, {
            type: pop ? 'bandpass' : 'highpass',
            freq: pop ? between(500, 900) : between(1500, 3500),
            q: pop ? 2 : 0.7,
            gain: pop ? between(0.15, 0.3) : between(0.04, 0.14),
            attack: 0.001,
            decay: pop ? between(0.04, 0.09) : between(0.004, 0.025),
            pan: between(-0.5, 0.5),
          })
        })
        break
      }
      case 'clock': {
        let tock = false
        this.#timers.every(1, 1, () => {
          tock = !tock
          burst(c, this.#gain, { type: 'bandpass', freq: tock ? 1500 : 2100, q: 6, gain: 0.25, attack: 0.001, decay: 0.03, pan: tock ? -0.15 : 0.15 })
        })
        break
      }
    }
  }

  stop() {
    const t = this.#c.ctx.currentTime
    this.#timers.clear()
    this.#gain.gain.cancelScheduledValues(t)
    this.#gain.gain.setTargetAtTime(0.0001, t, 0.6)
    setTimeout(() => {
      this.#sources.forEach((s) => s.stop())
      this.#gain.disconnect()
      this.#sway.disconnect()
      this.#send?.disconnect()
    }, 3000)
  }
}

// ───────────────────────────── Engine ─────────────────────────────

/** How much of the hall is heard. */
const room = (space: number) => 0.12 + space * space * 2.3

export interface Loaders {
  instrument: LoadInstrument
  piece: LoadPiece
}

export class AmbienceEngine {
  #songs: Songs | null = null
  #load: Loaders
  #room: GainNode | null = null
  /** The band begins a piece (null: there is no band). */
  onPiece: ((ensemble: Playing | null) => void) | null = null
  /** The band ends a piece: true makes it wait for `goOn`. */
  onPieceEnd: (() => boolean) | null = null
  /** Called when a track ends, or cannot be played (to move on). */
  onTrackEnd: ((failed: boolean) => void) | null = null

  #c: Context | null = null
  #master!: GainNode
  #analyser!: AnalyserNode
  #soundscape: Soundscape | Band | null = null
  #textures = new Map<LayerId, Texture>()
  #settings: AmbienceSettings | null = null
  #levels = new Float32Array(1024)
  #rest: ReturnType<typeof setTimeout> | undefined

  constructor(load: Loaders) {
    this.#load = load
  }

  get running() {
    return !!this.#c && this.#c.ctx.state === 'running'
  }

  #ensure(): Context {
    if (this.#c) return this.#c
    const ctx = new AudioContext({ latencyHint: 'playback' })
    this.#master = ctx.createGain()
    this.#master.gain.value = 0.0001
    // Warmth: roll off harsh highs, then a limiter so nothing ever clips.
    const warm = ctx.createBiquadFilter()
    warm.type = 'highshelf'
    warm.frequency.value = 6000
    warm.gain.value = -4
    const limiter = ctx.createDynamicsCompressor()
    limiter.threshold.value = -10
    limiter.knee.value = 8
    limiter.ratio.value = 12
    limiter.attack.value = 0.005
    limiter.release.value = 0.3
    this.#analyser = ctx.createAnalyser()
    this.#analyser.fftSize = 2048
    this.#master.connect(warm).connect(limiter).connect(this.#analyser).connect(ctx.destination)
    const { input: reverb, output: echo } = hall(ctx)
    this.#room = ctx.createGain()
    this.#room.gain.value = room(this.#settings?.space ?? 0.5)
    echo.connect(this.#room).connect(this.#master)
    this.#c = {
      ctx,
      out: this.#master,
      reverb,
      noise: { white: noiseBuffer(ctx, 'white'), pink: noiseBuffer(ctx, 'pink'), brown: noiseBuffer(ctx, 'brown') },
    }
    return this.#c
  }

  /** 1 normally; lower while a voice reads, so that it stays clear. */
  #duck = 1

  duck(level: number, playing: boolean) {
    this.#duck = level
    if (!this.#c || !playing || !this.#settings) return
    this.#master.gain.setTargetAtTime(Math.max(0.0001, this.#settings.master * level), this.#c.ctx.currentTime, 0.5)
  }

  /** Brings the sound in line with the settings (start, stop, levels). */
  async apply(s: AmbienceSettings, playing: boolean) {
    this.#settings = s
    if (!playing) {
      if (this.#c) {
        this.#master.gain.setTargetAtTime(0.0001, this.#c.ctx.currentTime, 0.8)
        this.#soundscape?.stop()
        this.#soundscape = null
        this.#textures.forEach((t) => t.stop())
        this.#textures.clear()
        // Once the echo is gone, nothing is worked out until the next time.
        const { ctx } = this.#c
        clearTimeout(this.#rest)
        this.#rest = setTimeout(() => void ctx.suspend().catch(() => {}), 10_000)
      }
      return
    }
    const c = this.#ensure()
    clearTimeout(this.#rest)
    if (c.ctx.state !== 'running') await c.ctx.resume().catch(() => {})
    this.#master.gain.setTargetAtTime(Math.max(0.0001, s.master * this.#duck), c.ctx.currentTime, FADE)

    this.#room?.gain.setTargetAtTime(room(s.space), c.ctx.currentTime, 0.5)

    const glow = s.soundscape.ensemble === 'glow'
    if (this.#soundscape && this.#soundscape instanceof Soundscape !== glow) {
      this.#soundscape.stop()
      this.#soundscape = null
    }
    if (s.soundscape.on) {
      if (this.#soundscape) this.#soundscape.update(s.soundscape)
      else if (glow) {
        this.#soundscape = new Soundscape(c, s.soundscape)
        this.onPiece?.(null)
      } else {
        const band = new Band(c, s.soundscape, this.#load.instrument, random)
        band.onPiece = (e) => this.onPiece?.(e)
        band.onEnd = () => this.onPieceEnd?.() ?? false
        this.#soundscape = band
      }
    } else if (this.#soundscape) {
      this.#soundscape.stop()
      this.#soundscape = null
    }

    for (const [id, layer] of Object.entries(s.layers) as [LayerId, LayerState][]) {
      const current = this.#textures.get(id)
      if (layer.on && current) current.update(layer, s.drift)
      else if (layer.on) this.#textures.set(id, new Texture(c, id, layer, s.drift))
      else if (current) {
        current.stop()
        this.#textures.delete(id)
      }
    }
  }

  /** Another piece, now. */
  skipPiece() {
    if (this.#soundscape instanceof Band) this.#soundscape.skip()
  }

  /** The band goes on after waiting for a song. */
  goOn() {
    if (this.#soundscape instanceof Band) this.#soundscape.resume()
  }

  /** Plays a track of the user's music (null: no music). */
  async music(song: Song | null, volume: number, playing: boolean) {
    if (!song || !playing) {
      this.#songs?.pause()
      return
    }
    const c = this.#ensure()
    if (c.ctx.state !== 'running') await c.ctx.resume().catch(() => {})
    this.#songs ??= new Songs(c.ctx, c.out, this.#load.piece, { ended: (failed) => this.onTrackEnd?.(failed) })
    this.#songs.play(song, volume)
  }

  /** Seconds heard of the current track, and those it lasts. */
  musicTime(): { at: number; lasts: number } {
    return this.#songs?.time ?? { at: 0, lasts: 0 }
  }

  musicSeek(part: number, volume: number) {
    this.#songs?.seek(part, volume)
  }

  /** Fades everything out over `seconds` (the sleep timer). */
  fadeOut(seconds: number) {
    if (this.#c) this.#master.gain.setTargetAtTime(0.0001, this.#c.ctx.currentTime, seconds / 4)
  }

  /** A page turned: a paper sound (if wanted) and the soundscape answers. */
  pageTurn() {
    const s = this.#settings
    if (!s) return
    if (s.pageTurn) {
      const c = this.#ensure()
      if (c.ctx.state !== 'running') c.ctx.resume().catch(() => {})
      const v = s.pageTurnVolume * 0.6
      burst(c, c.ctx.destination, { color: 'pink', type: 'bandpass', freq: 900, sweepTo: 3200, q: 0.8, gain: 0.25 * v + 0.0002, attack: 0.08, decay: 0.28, pan: 0.2 })
    }
    this.#soundscape?.react()
  }

  /** Current output loudness, 0 – 1, for visuals and tests. */
  level(): number {
    if (!this.#c) return 0
    this.#analyser.getFloatTimeDomainData(this.#levels)
    let sum = 0
    for (const v of this.#levels) sum += v * v
    return Math.min(1, Math.sqrt(sum / this.#levels.length) * 4)
  }

  /** Peak sample of the output, to check nothing clips. */
  peak(): number {
    if (!this.#c) return 0
    this.#analyser.getFloatTimeDomainData(this.#levels)
    let max = 0
    for (const v of this.#levels) max = Math.max(max, Math.abs(v))
    return max
  }
}
