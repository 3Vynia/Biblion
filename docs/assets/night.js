// One night, seen through a window: the sky from late evening to dawn, rain
// on the glass, far lights out of focus, and a reading lamp inside whose
// light follows the pointer a little. `t` goes from 0 (half past nine in the
// evening) to 1 (seven in the morning). Used by the site and by the video,
// which moves it frame by frame with `step`. No dependencies.
(function () {
  'use strict'

  // A small fixed random sequence, so every visit (and every video frame)
  // sees the same night.
  function random(seed) {
    let s = seed >>> 0
    return function () {
      s = (s + 0x6d2b79f5) >>> 0
      let x = s
      x = Math.imul(x ^ (x >>> 15), x | 1)
      x ^= x + Math.imul(x ^ (x >>> 7), x | 61)
      return ((x ^ (x >>> 14)) >>> 0) / 4294967296
    }
  }

  const mix = (a, b, k) => a + (b - a) * k
  const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x))
  const ease = (x) => x * x * (3 - 2 * x)
  const span = (t, a, b) => ease(clamp((t - a) / (b - a)))
  const hex = (h) => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)]
  const rgb = (c, a = 1) => `rgba(${c[0] | 0},${c[1] | 0},${c[2] | 0},${a})`

  // The sky through the night: [t, top, bottom].
  const SKY = [
    [0.0, '#141a2c', '#2a3048'],
    [0.2, '#0a0e1a', '#151a2b'],
    [0.7, '#080b15', '#12162a'],
    [0.84, '#1b1a33', '#3a2c48'],
    [0.93, '#5b4566', '#c98a74'],
    [1.0, '#9fb2c9', '#f2d3b3'],
  ].map(([t, a, b]) => [t, hex(a), hex(b)])

  function skyAt(t) {
    let i = 0
    while (i < SKY.length - 2 && t > SKY[i + 1][0]) i++
    const [t0, a0, b0] = SKY[i]
    const [t1, a1, b1] = SKY[i + 1]
    const k = ease(clamp((t - t0) / (t1 - t0)))
    return [a0.map((v, j) => mix(v, a1[j], k)), b0.map((v, j) => mix(v, b1[j], k))]
  }

  /** How hard it rains, how bright the lamp and the stars are, at `t`. */
  function weather(t) {
    return {
      rain: span(t, 0.12, 0.34) * (1 - span(t, 0.62, 0.78)),
      lamp: 1 - 0.75 * span(t, 0.88, 1),
      stars: span(t, 0.66, 0.74) * (1 - span(t, 0.86, 0.95)),
      day: span(t, 0.86, 1),
    }
  }

  function Night(canvas, options) {
    const o = Object.assign({ scale: 0.75, fps: 30, interactive: true }, options)
    const ctx = canvas.getContext('2d')
    const rand = random(7)
    let w = 0
    let h = 0
    let t = 0
    let clock = 0 // seconds of animation
    let lampOn = o.lampOn ?? 1 // 0…1, for switching it on
    let switchedAt = null
    const pointer = { x: 0.2, y: 0.3, tx: 0.2, ty: 0.3 }

    // Far lights: a street and windows across, out of focus.
    const bokeh = Array.from({ length: 34 }, () => ({
      x: rand(),
      y: 0.45 + rand() * 0.5,
      r: 8 + rand() * 38,
      warm: rand() < 0.7,
      a: 0.05 + rand() * 0.14,
      tw: rand() * 6.28,
    }))
    const stars = Array.from({ length: 90 }, () => ({ x: rand(), y: rand() * 0.55, a: 0.3 + rand() * 0.7, tw: rand() * 6.28 }))
    // Streaks falling outside, and drops sliding down the glass.
    const streaks = Array.from({ length: 220 }, () => ({ x: rand(), y: rand(), len: 0.02 + rand() * 0.05, v: 0.9 + rand() * 0.8, a: 0.05 + rand() * 0.12 }))
    const drops = Array.from({ length: 70 }, () => ({ x: rand(), y: rand(), r: 1.2 + rand() * 3.2, v: 0.004 + rand() * 0.03, stick: rand() * 4, trail: [] }))
    const beads = Array.from({ length: 260 }, () => ({ x: rand(), y: rand(), r: 0.5 + rand() * 1.6 }))

    function resize() {
      const dpr = Math.min(window.devicePixelRatio || 1, 2)
      const cw = canvas.clientWidth || window.innerWidth
      const ch = canvas.clientHeight || window.innerHeight
      w = Math.max(1, Math.round(cw * dpr * o.scale))
      h = Math.max(1, Math.round(ch * dpr * o.scale))
      canvas.width = w
      canvas.height = h
    }

    function draw() {
      const wx = weather(t)
      const [top, bottom] = skyAt(t)
      const lamp = wx.lamp * lampOn
      const u = Math.min(w, h)

      // Sky.
      const g = ctx.createLinearGradient(0, 0, 0, h)
      g.addColorStop(0, rgb(top))
      g.addColorStop(1, rgb(bottom))
      ctx.fillStyle = g
      ctx.fillRect(0, 0, w, h)

      // Stars once the rain has gone.
      if (wx.stars > 0.01) {
        for (const s of stars) {
          const a = s.a * wx.stars * (0.7 + 0.3 * Math.sin(clock * 1.3 + s.tw))
          ctx.fillStyle = `rgba(235,232,255,${a})`
          ctx.fillRect(s.x * w, s.y * h, Math.max(1, u * 0.002), Math.max(1, u * 0.002))
        }
      }

      // Far lights, blurred by the wet glass; fewer as the day comes.
      ctx.globalCompositeOperation = 'lighter'
      for (const b of bokeh) {
        const a = b.a * (1 - wx.day * 0.9) * (0.85 + 0.15 * Math.sin(clock * 0.4 + b.tw)) * (0.6 + 0.6 * wx.rain)
        const r = (b.r / 600) * u * (1 + wx.rain * 0.5)
        const x = b.x * w
        const y = b.y * h
        const c = b.warm ? '255,190,120' : '150,180,255'
        const rg = ctx.createRadialGradient(x, y, 0, x, y, r)
        rg.addColorStop(0, `rgba(${c},${a})`)
        rg.addColorStop(0.7, `rgba(${c},${a * 0.6})`)
        rg.addColorStop(1, `rgba(${c},0)`)
        ctx.fillStyle = rg
        ctx.fillRect(x - r, y - r, r * 2, r * 2)
      }

      // Rain falling outside.
      if (wx.rain > 0.01) {
        ctx.strokeStyle = 'rgba(190,205,235,1)'
        ctx.lineWidth = Math.max(1, u * 0.0012)
        const n = Math.floor(streaks.length * wx.rain)
        for (let i = 0; i < n; i++) {
          const s = streaks[i]
          const y = ((s.y + clock * s.v * 0.9) % 1.2) - 0.1
          const x = s.x + y * 0.04
          ctx.globalAlpha = s.a * wx.rain
          ctx.beginPath()
          ctx.moveTo(x * w, y * h)
          ctx.lineTo((x + s.len * 0.04) * w, (y + s.len) * h)
          ctx.stroke()
        }
        ctx.globalAlpha = 1
      }
      ctx.globalCompositeOperation = 'source-over'

      // The lamp inside, reflected in the glass and lighting the room.
      if (lamp > 0.01) {
        pointer.x = mix(pointer.x, pointer.tx, 0.04)
        pointer.y = mix(pointer.y, pointer.ty, 0.04)
        const flicker = switchedAt === null ? 1 : flick(clock - switchedAt)
        const lx = mix(0.16, pointer.x, 0.35) * w
        const ly = mix(0.22, pointer.y, 0.35) * h
        const r = u * 1.25
        ctx.globalCompositeOperation = 'lighter'
        const lg = ctx.createRadialGradient(lx, ly, 0, lx, ly, r)
        const a = 0.62 * lamp * flicker
        lg.addColorStop(0, `rgba(255,214,150,${a})`)
        lg.addColorStop(0.12, `rgba(236,178,96,${a * 0.62})`)
        lg.addColorStop(0.32, `rgba(180,116,52,${a * 0.28})`)
        lg.addColorStop(0.6, `rgba(110,70,32,${a * 0.08})`)
        lg.addColorStop(1, 'rgba(60,40,20,0)')
        ctx.fillStyle = lg
        ctx.fillRect(0, 0, w, h)
        ctx.globalCompositeOperation = 'source-over'
      }

      // Drops on the glass: still beads, and some that slide down.
      const wet = Math.max(wx.rain, 0.35 * span(t, 0.12, 0.3) * (1 - span(t, 0.8, 0.95)))
      if (wet > 0.01) {
        const n = Math.floor(beads.length * wet)
        for (let i = 0; i < n; i++) {
          const b = beads[i]
          dropAt(b.x * w, b.y * h, (b.r / 900) * u * 2, wet * 0.5, lamp)
        }
        const m = Math.floor(drops.length * wx.rain)
        for (let i = 0; i < m; i++) {
          const d = drops[i]
          const r = (d.r / 900) * u * 2
          for (let k = 0; k < d.trail.length; k++) dropAt(d.trail[k][0] * w, d.trail[k][1] * h, r * 0.35, 0.35 * wx.rain * (k / d.trail.length), lamp)
          dropAt(d.x * w, d.y * h, r, 0.9 * wx.rain, lamp)
        }
      }

      // The edges of the window, darker.
      const vg = ctx.createRadialGradient(w * 0.5, h * 0.45, u * 0.3, w * 0.5, h * 0.5, Math.max(w, h) * 0.8)
      vg.addColorStop(0, 'rgba(0,0,0,0)')
      vg.addColorStop(1, `rgba(4,5,10,${0.55 * (1 - wx.day * 0.8)})`)
      ctx.fillStyle = vg
      ctx.fillRect(0, 0, w, h)
    }

    // A drop of water: dark rim, light from the lamp in it.
    function dropAt(x, y, r, a, lamp) {
      if (r < 0.4 || a < 0.01) return
      ctx.fillStyle = `rgba(10,14,24,${0.35 * a})`
      ctx.beginPath()
      ctx.arc(x, y + r * 0.25, r, 0, 6.283)
      ctx.fill()
      ctx.fillStyle = `rgba(255,${mix(220, 214, lamp)},${mix(235, 160, lamp)},${0.55 * a})`
      ctx.beginPath()
      ctx.arc(x - r * 0.3, y - r * 0.3, r * 0.45, 0, 6.283)
      ctx.fill()
    }

    // The lamp coming on: two quick flickers, then steady.
    function flick(s) {
      if (s < 0) return 0
      if (s < 0.08) return 0.7
      if (s < 0.16) return 0.15
      if (s < 0.3) return 0.85
      if (s < 0.38) return 0.4
      return Math.min(1, 0.85 + s * 0.4)
    }

    function move(dt) {
      clock += dt
      const wx = weather(t)
      for (const d of drops) {
        if (d.stick > 0) {
          d.stick -= dt
          continue
        }
        d.trail.push([d.x, d.y])
        if (d.trail.length > 14) d.trail.shift()
        d.y += d.v * dt * (0.5 + wx.rain) * 6
        d.x += Math.sin(clock * 3 + d.r * 10) * 0.0003
        if (d.y > 1.05) {
          d.y = -0.05
          d.x = rand()
          d.trail = []
          d.stick = rand() * 3
        }
        if (rand() < dt * 0.6) d.stick = rand() * 1.2 // drops stop and go
      }
    }

    let raf = 0
    let last = 0
    let running = false
    function frame(now) {
      raf = requestAnimationFrame(frame)
      if (now - last < 1000 / o.fps - 1) return
      const dt = last ? Math.min(0.1, (now - last) / 1000) : 0
      last = now
      move(dt)
      draw()
    }

    function onPointer(e) {
      pointer.tx = e.clientX / window.innerWidth
      pointer.ty = e.clientY / window.innerHeight
    }

    const api = {
      /** Where the night is: 0 evening, 1 morning. */
      set(value) {
        t = clamp(value)
        if (!running) draw()
      },
      get t() {
        return t
      },
      weather: () => weather(t),
      /** Turns the lamp on, with its flicker. */
      switchOn() {
        lampOn = 1
        switchedAt = clock
        if (!running) draw()
      },
      /** For the video: moves the night by `dt` seconds and draws it. */
      step(dt) {
        move(dt)
        draw()
      },
      /** For the video: where the lamp's light leans, 0…1 on each side. */
      lean(x, y) {
        pointer.tx = x
        pointer.ty = y
      },
      start() {
        if (running) return
        running = true
        last = 0
        raf = requestAnimationFrame(frame)
      },
      stop() {
        running = false
        cancelAnimationFrame(raf)
      },
      resize() {
        resize()
        draw()
      },
    }

    resize()
    if (o.interactive) {
      window.addEventListener('resize', api.resize)
      window.addEventListener('pointermove', onPointer, { passive: true })
    }
    draw()
    return api
  }

  window.BiblionNight = { Night, weather }
})()
