// Plays what `band.ts` writes with the recorded instruments: one piece after
// another, each bar a few seconds before it is heard.

import { INSTRUMENTS, PLAYERS, compose, nearest, pickEnsemble, type Bar, type InstrumentId, type Note, type Playing } from './band'
import { scapeParams } from './composer'
import type { SoundscapeState } from './settings'

/** Interleaved 16-bit samples as a buffer to play. */
export function toBuffer(ctx: BaseAudioContext, samples: Int16Array, channels: number, rate: number): AudioBuffer | null {
  const length = Math.floor(samples.length / channels)
  if (!length) return null
  const buffer = ctx.createBuffer(channels, length, rate)
  for (let ch = 0; ch < channels; ch++) {
    const out = new Float32Array(length)
    for (let i = 0, k = ch; i < length; i++, k += channels) out[i] = samples[k] / 32768
    buffer.copyToChannel(out, ch)
  }
  return buffer
}

/** Seconds between planning a bar and hearing it: windows in the background are slow to wake. */
const AHEAD = 5
/** Silence between two pieces, while the last notes ring. */
const REST = 3.5
const PAD_RATE = 24_000
const PAD_SECONDS = 8
const PAD_NOTES = [48, 62]

/** One long soft note of many strings, which can be repeated without a seam. */
function strings(ctx: BaseAudioContext, midi: number, random: () => number): AudioBuffer {
  const length = PAD_RATE * PAD_SECONDS
  const buffer = ctx.createBuffer(2, length, PAD_RATE)
  const sides = [new Float32Array(length), new Float32Array(length)]
  const hz = 440 * 2 ** ((midi - 69) / 12)
  const size = 2048
  for (let v = 0; v < 7; v++) {
    const wave = new Float32Array(size)
    for (let k = 1; k <= 8; k++) {
      const [level, phase] = [k ** -1.2 / Math.sqrt(1 + ((k * hz) / 1800) ** 4), random() * 2 * Math.PI]
      for (let i = 0; i < size; i++) wave[i] += level * Math.sin((2 * Math.PI * k * i) / size + phase)
    }
    // Whole turns in the buffer, so that the end meets the beginning.
    const turns = Math.round(hz * 2 ** (((random() - 0.5) * 15) / 1200) * PAD_SECONDS)
    const breaths = 1 + Math.floor(random() * 3)
    const [pan, start] = [0.1 + (0.8 * v) / 6, random() * 2 * Math.PI]
    for (let i = 0; i < length; i++) {
      const at = ((i * turns) / length) % 1
      const s = wave[(at * size) | 0] * (1 + 0.35 * Math.sin((2 * Math.PI * breaths * i) / length + start))
      sides[0][i] += s * Math.sqrt(1 - pan)
      sides[1][i] += s * Math.sqrt(pan)
    }
  }
  let sum = 0
  for (const side of sides) for (const s of side) sum += s * s
  const level = 0.06 / Math.sqrt(sum / (2 * length))
  sides.forEach((side, ch) => buffer.copyToChannel(side.map((s) => s * level), ch))
  return buffer
}

export interface Stage {
  ctx: AudioContext
  out: AudioNode
  reverb: AudioNode
}

export type LoadInstrument = (name: InstrumentId) => Promise<ArrayBuffer>

/** What each instrument is like in the room: where, how far, and how bright (Hz). */
const PLACE: Record<InstrumentId, { pan: number; lead: number; wet: number; bright: number }> = {
  guitar: { pan: -0.22, lead: 0.24, wet: 0.55, bright: 3600 },
  piano: { pan: 0, lead: 0.2, wet: 0.5, bright: 2100 },
  electric: { pan: -0.2, lead: 0.22, wet: 0.7, bright: 2200 },
  cello: { pan: -0.32, lead: 0.3, wet: 0.9, bright: 1500 },
  harp: { pan: 0.3, lead: -0.1, wet: 0.8, bright: 3600 },
}

interface Channel {
  input: GainNode
  tone: BiquadFilterNode
  bright: number
}

export class Band {
  #s: Stage
  #load: LoadInstrument
  #random: () => number
  #state: SoundscapeState
  #bus: GainNode
  #send: GainNode
  #padTone: BiquadFilterNode
  #instruments = new Map<InstrumentId, Promise<AudioBuffer | null>>()
  #pads: AudioBuffer[]
  #channels = new Map<string, Channel>()
  #nodes: AudioNode[] = []
  /** Everything that sounds or waits, with the gain that silences it. */
  #sounding = new Set<{ src: AudioScheduledSourceNode; gain: GainNode }>()
  #timer: ReturnType<typeof setTimeout> | undefined
  #bars: Bar[] = []
  #n = 0
  #next = 0
  #playing: Playing | null = null
  #now: Bar | null = null
  #turn = 0
  #stopped = false
  #held = false
  #lastAnswer = 0

  /** A piece begins. */
  onPiece: ((ensemble: Playing) => void) | null = null
  /** A piece has ended: true keeps the band quiet until `resume`. */
  onEnd: (() => boolean) | null = null

  constructor(stage: Stage, state: SoundscapeState, load: LoadInstrument, random: () => number) {
    this.#s = stage
    this.#state = state
    this.#load = load
    this.#random = random
    const { ctx } = stage
    this.#bus = ctx.createGain()
    this.#bus.gain.value = 0.0001
    this.#bus.connect(stage.out)
    this.#send = ctx.createGain()
    this.#send.connect(stage.reverb)
    this.#padTone = ctx.createBiquadFilter()
    this.#padTone.type = 'lowpass'
    this.#padTone.Q.value = 0.3
    const padSend = ctx.createGain()
    padSend.gain.value = 0.55
    this.#padTone.connect(this.#bus)
    this.#padTone.connect(padSend).connect(this.#send)
    this.#pads = PAD_NOTES.map((m) => strings(ctx, m, random))
    this.#applyState(0.6)
    this.begin()
  }

  #applyState(slow: number) {
    const t = this.#s.ctx.currentTime
    const { volume } = this.#state
    const { padCutoff } = scapeParams(this.#state, new Date().getHours())
    // The dry sound and its echo go to different places: both follow the volume.
    this.#bus.gain.setTargetAtTime(Math.max(0.0001, volume * 1.5), t, slow)
    this.#send.gain.setTargetAtTime(Math.max(0.0001, volume * 1.5), t, slow)
    this.#padTone.frequency.setTargetAtTime(padCutoff, t, 2)
    this.#channels.forEach((c) => c.tone.frequency.setTargetAtTime(this.#brightness(c.bright), t, 1))
  }

  #brightness = (hz: number) => Math.min(11_000, hz * 2 ** ((this.#state.warmth - 0.5) * 2.4))

  update(state: SoundscapeState) {
    const other = state.mode !== this.#state.mode || state.ensemble !== this.#state.ensemble
    this.#state = state
    this.#applyState(0.8)
    if (other && !this.#held) this.skip()
  }

  /** Leaves this piece and starts another one. */
  skip() {
    this.#hush(1.2)
    this.#held = false
    this.begin(0.8)
  }

  /** The band may go on after waiting. */
  resume() {
    if (this.#held) {
      this.#held = false
      this.begin()
    }
  }

  async begin(after = 0.1) {
    const turn = ++this.#turn
    clearTimeout(this.#timer)
    const { ensemble, mode, energy } = this.#state
    const next = ensemble === 'auto' || ensemble === 'glow' ? pickEnsemble(mode, this.#playing, this.#random) : ensemble
    this.#playing = next
    // Only the instruments in use are kept in memory.
    for (const known of this.#instruments.keys()) if (!PLAYERS[next].includes(known)) this.#instruments.delete(known)
    await Promise.all(PLAYERS[next].map((i) => this.#instrument(i)))
    if (this.#stopped || turn !== this.#turn) return
    this.#bars = compose({ mode, ensemble: next, energy, seed: Math.floor(this.#random() * 2 ** 31) })
    this.#n = 0
    this.#next = this.#s.ctx.currentTime + after
    this.onPiece?.(next)
    this.#plan()
  }

  #instrument(name: InstrumentId): Promise<AudioBuffer | null> {
    let wait = this.#instruments.get(name)
    if (!wait) {
      wait = this.#load(name)
        .then((data) => {
          const [rate, channels] = new Uint32Array(data, 0, 2)
          return toBuffer(this.#s.ctx, new Int16Array(data, 12), channels, rate)
        })
        .catch((e) => {
          console.error(`could not load the ${name}`, e)
          return null
        })
      this.#instruments.set(name, wait)
    }
    return wait
  }

  /** Puts the bars that come soon on the clock. */
  #plan() {
    const { ctx } = this.#s
    const turn = this.#turn
    while (this.#n < this.#bars.length && this.#next - ctx.currentTime < AHEAD) {
      // The computer slept, or the window was frozen: go on from now.
      if (this.#next < ctx.currentTime) this.#next = ctx.currentTime + 0.1
      const bar = this.#bars[this.#n++]
      this.#playBar(bar, this.#next)
      this.#next += bar.seconds
    }
    const left = this.#next - ctx.currentTime
    if (this.#n < this.#bars.length) this.#timer = setTimeout(() => this.#plan(), Math.max(200, (left - AHEAD + 0.2) * 1000))
    else
      this.#timer = setTimeout(() => {
        if (turn !== this.#turn) return
        if (this.onEnd?.()) this.#held = true
        else this.begin(0.3)
      }, (left + REST) * 1000)
  }

  #channel(inst: InstrumentId, lead: boolean): Channel {
    const id = `${inst}${lead}`
    const known = this.#channels.get(id)
    if (known) return known
    const { ctx } = this.#s
    const place = PLACE[inst]
    const input = ctx.createGain()
    const tone = ctx.createBiquadFilter()
    tone.type = 'lowpass'
    tone.Q.value = 0.4
    tone.frequency.value = this.#brightness(place.bright)
    const pan = ctx.createStereoPanner()
    pan.pan.value = lead ? place.lead : place.pan
    const wet = ctx.createGain()
    wet.gain.value = place.wet * (lead ? 1.35 : 1)
    input.connect(tone).connect(pan)
    pan.connect(this.#bus)
    pan.connect(wet).connect(this.#send)
    this.#nodes.push(input)
    if (inst === 'electric') {
      // The trembling of an old amplifier.
      input.gain.value = 0.86
      const shake = ctx.createOscillator()
      shake.frequency.value = 4.3
      const depth = ctx.createGain()
      depth.gain.value = 0.14
      shake.connect(depth).connect(input.gain)
      shake.start()
      this.#nodes.push(shake)
    }
    const channel = { input, tone, bright: place.bright }
    this.#channels.set(id, channel)
    return channel
  }

  #keep(src: AudioScheduledSourceNode, gain: GainNode) {
    const one = { src, gain }
    this.#sounding.add(one)
    src.onended = () => {
      gain.disconnect()
      this.#sounding.delete(one)
    }
  }

  async #playBar(bar: Bar, at: number) {
    const turn = this.#turn
    const { ctx } = this.#s
    const loaded = new Map<InstrumentId, AudioBuffer | null>()
    for (const inst of new Set(bar.notes.map((n) => n.inst))) loaded.set(inst, await this.#instrument(inst))
    if (turn !== this.#turn || this.#stopped) return
    this.#now = bar
    for (const n of bar.notes) {
      const buffer = loaded.get(n.inst)
      if (buffer) this.#note(buffer, n, at + n.at)
    }
    bar.pads.forEach(({ midi, level }) => {
      const base = midi < 55 ? 0 : 1
      const src = ctx.createBufferSource()
      src.buffer = this.#pads[base]
      src.loop = true
      src.playbackRate.value = 2 ** ((midi - PAD_NOTES[base]) / 12)
      const gain = ctx.createGain()
      const [come, go] = [Math.min(4, bar.seconds * 0.5), 5]
      gain.gain.setValueAtTime(0, at)
      gain.gain.linearRampToValueAtTime(level, at + come)
      gain.gain.setValueAtTime(level, at + bar.seconds - 0.5)
      gain.gain.linearRampToValueAtTime(0, at + bar.seconds + go)
      src.connect(gain).connect(this.#padTone)
      src.start(at, this.#random() * PAD_SECONDS)
      src.stop(at + bar.seconds + go + 0.1)
      this.#keep(src, gain)
    })
  }

  #note(buffer: AudioBuffer, n: Note, at: number) {
    const { ctx } = this.#s
    const { slot, gain: loud } = INSTRUMENTS[n.inst]
    const { index, rate } = nearest(n.inst, n.midi)
    const src = ctx.createBufferSource()
    src.buffer = buffer
    src.playbackRate.value = rate
    const gain = ctx.createGain()
    const level = n.level * loud
    const whole = slot / rate
    const long = n.length ? Math.min(n.length, whole - 0.1) : whole
    const t = Math.max(at, ctx.currentTime + 0.005)
    if (n.attack) {
      gain.gain.setValueAtTime(0, t)
      gain.gain.linearRampToValueAtTime(level, t + Math.min(n.attack, long * 0.5))
    } else gain.gain.setValueAtTime(level, t)
    const leave = n.length ? Math.min(2, long * 0.45) : 0.15
    gain.gain.setValueAtTime(level, t + long - leave)
    gain.gain.linearRampToValueAtTime(0, t + long - 0.01)
    src.connect(gain).connect(this.#channel(n.inst, n.lead).input)
    src.start(t, index * slot, slot)
    src.stop(t + long)
    this.#keep(src, gain)
  }

  /** A page was turned: one soft note that fits. */
  async react() {
    const { ctx } = this.#s
    if (!this.#state.reactToReading || !this.#playing || !this.#now || this.#held || ctx.currentTime - this.#lastAnswer < 1.5) return
    this.#lastAnswer = ctx.currentTime
    const inst = this.#playing === 'strings' ? 'piano' : PLAYERS[this.#playing][0]
    const buffer = await this.#instrument(inst)
    const { chord } = this.#now
    const fits = Array.from({ length: 13 }, (_, i) => 64 + i).filter((m) => chord.includes(m % 12))
    if (!buffer || !fits.length || this.#stopped) return
    this.#note(buffer, { at: 0, inst, midi: fits[Math.floor(this.#random() * fits.length)], level: 0.32, lead: true }, ctx.currentTime + 0.02)
  }

  #hush(seconds: number) {
    clearTimeout(this.#timer)
    this.#turn++
    const t = this.#s.ctx.currentTime
    this.#sounding.forEach(({ src, gain }) => {
      const now = gain.gain.value
      gain.gain.cancelScheduledValues(t)
      gain.gain.setValueAtTime(now, t)
      gain.gain.linearRampToValueAtTime(0, t + seconds)
      src.stop(t + seconds + 0.05)
    })
  }

  stop() {
    this.#stopped = true
    this.#hush(2.2)
    setTimeout(() => {
      this.#nodes.forEach((n) => {
        if (n instanceof OscillatorNode) n.stop()
        n.disconnect()
      })
      this.#bus.disconnect()
      // What is left of the echo goes on alone.
      setTimeout(() => this.#send.disconnect(), 6000)
    }, 2500)
  }
}
