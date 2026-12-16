// Plays the voice, one piece after another, with what its style adds: a
// deeper tone and the echo of an empty room.

import { STYLES, type VoiceStyle } from './settings'

/** The voices come rather quiet. */
const LOUDER = 1.9

export interface Sound {
  data: Float32Array<ArrayBuffer>
  rate: number
}

export function samples(pcm: ArrayBuffer, rate: number): Sound {
  const ints = new Int16Array(pcm, 0, pcm.byteLength >> 1)
  const out = new Float32Array(ints.length)
  for (let i = 0; i < ints.length; i++) out[i] = ints[i] / 32768
  return { data: out, rate }
}

/** The echo: noise that dies away, darker as it goes. */
function room(ctx: BaseAudioContext): AudioBuffer {
  const length = Math.round(ctx.sampleRate * 2.4)
  const buffer = ctx.createBuffer(2, length, ctx.sampleRate)
  for (let c = 0; c < 2; c++) {
    const data = buffer.getChannelData(c)
    let low = 0
    for (let i = 0; i < length; i++) {
      const t = i / length
      low += (Math.random() * 2 - 1 - low) * (0.5 - 0.42 * t)
      data[i] = low * (1 - t) ** 3.5
    }
  }
  return buffer
}

export class VoiceOutput {
  #ctx = new AudioContext({ latencyHint: 'playback' })
  #in = this.#ctx.createGain()
  #bass = this.#ctx.createBiquadFilter()
  #echo = this.#ctx.createGain()
  #room: ConvolverNode | null = null
  #node: AudioBufferSourceNode | null = null
  #rate = 1

  constructor() {
    this.#in.gain.value = LOUDER
    this.#bass.type = 'lowshelf'
    this.#bass.frequency.value = 180
    const limit = this.#ctx.createDynamicsCompressor()
    limit.threshold.value = -6
    limit.knee.value = 6
    limit.ratio.value = 12
    limit.attack.value = 0.003
    limit.release.value = 0.2
    this.#in.connect(this.#bass).connect(limit).connect(this.#ctx.destination)
    this.#echo.connect(limit)
  }

  /** 1 is as loud as it comes. */
  volume(v: number) {
    this.#in.gain.value = LOUDER * v
  }

  style(id: VoiceStyle) {
    const s = STYLES[id]
    this.#rate = s.rate
    this.#bass.gain.value = s.bass
    this.#echo.gain.value = s.echo
    if (s.echo && !this.#room) {
      this.#room = this.#ctx.createConvolver()
      this.#room.buffer = room(this.#ctx)
      this.#bass.connect(this.#room).connect(this.#echo)
    } else if (!s.echo && this.#room) {
      // Taken out and not just silenced, so that it costs nothing.
      this.#bass.disconnect(this.#room)
      this.#room.disconnect()
      this.#room = null
    }
  }

  async wake() {
    await this.#ctx.resume().catch(() => {})
  }

  /** Plays after `wait` seconds of silence; `ended` is not called if stopped. */
  play({ data, rate }: Sound, wait: number, ended: () => void) {
    this.stop()
    const buffer = this.#ctx.createBuffer(1, Math.max(1, data.length), rate)
    buffer.copyToChannel(data, 0)
    const node = this.#ctx.createBufferSource()
    node.buffer = buffer
    node.playbackRate.value = this.#rate
    node.connect(this.#in)
    node.onended = () => {
      if (this.#node !== node) return
      this.#node = null
      ended()
    }
    this.#node = node
    node.start(this.#ctx.currentTime + wait)
  }

  stop() {
    const node = this.#node
    this.#node = null
    node?.stop()
    node?.disconnect()
  }

  pause() {
    void this.#ctx.suspend()
  }

  close() {
    this.stop()
    void this.#ctx.close()
  }
}
