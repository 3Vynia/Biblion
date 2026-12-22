// One night of reading, a minute long and without a cut. Everything on screen
// is worked out from the time alone, so render.mjs can film it frame by frame
// and every take is the same. ?lang=es for Spanish, ?play to watch it.
;(function () {
  'use strict'
  const query = new URLSearchParams(location.search)
  const LANG = query.get('lang') === 'es' ? 'es' : 'en'
  const FPS = 30
  const LENGTH = 60
  const W = 1920
  const H = 1080

  const TEXT = {
    en: {
      hero: ['A night with your books.', 'Your books, comics and audiobooks, on your computer.'],
      library: ['Every book in its place.', 'Your whole library, tidy and fast.'],
      reading: ['Read the way you like.', 'EPUB, PDF, comics and manga, in one reader.'],
      listen: ['Close your eyes and listen.', 'Natural voices read to you, made on your computer.'],
      rain: ['Let it rain.', 'Music that never repeats, with rain, a fire or a night train.'],
      free: ['One more chapter.', 'Classics, audiobooks and manga, when you want them.'],
      stats: ['The nights add up.', 'Every day, month and year of reading.'],
      privacy: ['Nothing leaves the room.', ''],
      promises: ['No account.', 'No usage data.', 'Nothing online until you ask.'],
      morning: ['Good morning.', ''],
      end: 'Free, for Windows and Linux.',
    },
    es: {
      hero: ['Una noche con tus libros.', 'Tus libros, cómics y audiolibros, en tu ordenador.'],
      library: ['Cada libro en su sitio.', 'Toda tu biblioteca, ordenada y rápida.'],
      reading: ['Lee como te guste.', 'EPUB, PDF, cómics y manga, en un solo lector.'],
      listen: ['Cierra los ojos y escucha.', 'Voces naturales que te leen, creadas en tu ordenador.'],
      rain: ['Que llueva.', 'Música que nunca se repite, con lluvia, una chimenea o un tren nocturno.'],
      free: ['Un capítulo más.', 'Clásicos, audiolibros y manga, cuando los quieras.'],
      stats: ['Las noches suman.', 'Cada día, mes y año de lectura.'],
      privacy: ['Nada sale de la habitación.', ''],
      promises: ['Sin cuenta.', 'Sin datos de uso.', 'Nada en línea hasta que lo pidas.'],
      morning: ['Buenos días.', ''],
      end: 'Gratis, para Windows y Linux.',
    },
  }[LANG]

  // The clock: seconds of film → hour of the night.
  const KNOTS = [
    [0, '21:30'],
    [5, '22:00'],
    [12, '23:00'],
    [19, '00:00'],
    [26, '01:00'],
    [33, '02:00'],
    [39, '04:00'],
    [44, '05:00'],
    [50.6, '05:40'],
    [53.2, '07:00'],
  ].map(([s, hm]) => {
    const [h, m] = hm.split(':').map(Number)
    return [s, (h < 12 ? h + 24 : h) * 60 + m]
  })
  const START = 21.5 * 60
  const NIGHT = 9.5 * 60

  // What is seen, and when. `side` is where the words are.
  const SCENES = [
    { key: 'hero', from: 0, to: 5, side: 'left', shots: [['home', 0]], words: 2.0 },
    { key: 'library', from: 5, to: 12, side: 'right', at: '22:00', shots: [['library', 4.6], ['library-dune', 8.6]] },
    { key: 'reading', from: 12, to: 19, side: 'left', at: '23:00', shots: [['reader', 11.6]] },
    { key: 'listen', from: 19, to: 26, side: 'right', at: '00:00', shots: [['reader-aloud', 18.6], ['audiobook', 22.4]] },
    { key: 'rain', from: 26, to: 33, side: 'left', at: '01:00', shots: [['ambience', 25.6]] },
    { key: 'free', from: 33, to: 39, side: 'right', at: '02:00', shots: [['free', 32.6]] },
    { key: 'stats', from: 39, to: 44, side: 'left', at: '04:00', shots: [['stats', 38.6]] },
    { key: 'privacy', from: 44, to: 51, side: 'left', at: '05:00', shots: [] },
    { key: 'morning', from: 51, to: 55, side: 'center', shots: [] },
  ]
  const SCREEN_GONE = 44 // the screen leaves before dawn
  const END = 55.2 // the name comes

  // The CD of the audiobook, where it is in the picture (fractions of its width).
  const DISC = { x: 0.3639, y: 0.3215 * (1350 / 2160), r: 0.0955 }

  const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x))
  const ease = (x) => x * x * (3 - 2 * x)
  const out = (x) => 1 - Math.pow(1 - x, 3)
  const span = (s, a, b) => ease(clamp((s - a) / (b - a)))
  const mix = (a, b, k) => a + (b - a) * k
  const mixColor = (a, b, k) => {
    const p = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16))
    const [x, y] = [p(a), p(b)]
    return `rgb(${x.map((v, i) => Math.round(mix(v, y[i], k))).join(',')})`
  }

  function minutesAt(s) {
    for (let i = 0; i < KNOTS.length - 1; i++) {
      const [s0, m0] = KNOTS[i]
      const [s1, m1] = KNOTS[i + 1]
      if (s < s1) return mix(m0, m1, clamp((s - s0) / (s1 - s0)))
    }
    return KNOTS[KNOTS.length - 1][1]
  }
  const label = (m) => {
    const v = Math.floor(m) % (24 * 60)
    return `${String(Math.floor(v / 60)).padStart(2, '0')}:${String(v % 60).padStart(2, '0')}`
  }

  // ── Building the page ─────────────────────────────────────────────
  const screen = document.getElementById('screen')
  const glow = document.getElementById('glow')
  const clock = document.getElementById('clock')
  const titles = document.getElementById('titles')
  const promises = document.getElementById('promises')
  const end = document.getElementById('end')
  end.querySelector('.line').textContent = TEXT.end

  const SCREEN = { w: 1072, h: 670 }
  const images = new Map()
  for (const s of SCENES)
    for (const [name] of s.shots) {
      if (images.has(name)) continue
      const img = document.createElement('img')
      img.src = `../../target/film/shots/${name}.png`
      img.style.opacity = 0
      screen.insertBefore(img, glow)
      images.set(name, img)
    }
  const disc = document.createElement('div')
  disc.className = 'disc'
  const d = { left: (DISC.x - DISC.r) * SCREEN.w, top: (DISC.y - DISC.r) * SCREEN.w, size: DISC.r * 2 * SCREEN.w }
  Object.assign(disc.style, {
    inset: 'auto',
    left: `${d.left}px`,
    top: `${d.top}px`,
    width: `${d.size}px`,
    height: `${d.size}px`,
    backgroundImage: 'url(../../target/film/shots/audiobook.png)',
    backgroundSize: `${SCREEN.w}px ${SCREEN.h}px`,
    backgroundPosition: `${-d.left}px ${-d.top}px`,
    opacity: 0,
  })
  screen.insertBefore(disc, glow)

  // Words come one by one, so each scene's title is its own element.
  const blocks = SCENES.map((s) => {
    const el = document.createElement('div')
    el.className = 'words'
    const [title, sub] = TEXT[s.key]
    el.innerHTML =
      (s.at ? `<p class="at">${s.at}</p>` : '') +
      `<h1>${title
        .split(' ')
        .map((w) => `<span class="w">${w} </span>`)
        .join('')}</h1>` +
      (sub ? `<p class="sub">${sub}</p>` : '')
    const sideX = { left: 130, right: 1250, center: 0 }[s.side]
    Object.assign(el.style, {
      left: `${sideX}px`,
      width: s.side === 'center' ? '1920px' : s.side === 'right' ? '580px' : '540px',
      textAlign: s.side === 'center' ? 'center' : 'left',
      top: '0px',
    })
    const subEl = el.querySelector('.sub')
    if (subEl) Object.assign(subEl.style, { fontSize: '34px', lineHeight: '1.4', margin: '34px 0 0', color: '#cfc4ad' })
    titles.appendChild(el)
    return { scene: s, el, at: el.querySelector('.at'), words: [...el.querySelectorAll('.w')], sub: subEl }
  })
  const promiseEls = TEXT.promises.map((p) => {
    const el = document.createElement('p')
    el.textContent = p
    promises.appendChild(el)
    return el
  })

  // Where the screen stands for each side of the words.
  const PLACE = {
    left: { x: 1920 - 96 - SCREEN.w, y: 222, turn: -7 },
    right: { x: 96, y: 222, turn: 7 },
    center: { x: (1920 - SCREEN.w) / 2, y: 240, turn: 0 },
  }

  // ── The film ──────────────────────────────────────────────────────
  const night = window.BiblionNight.Night(document.getElementById('night'), { scale: 1, interactive: false, lampOn: 0 })
  let lampSwitched = false
  let seconds = 0

  // Film grain: a few fixed frames of noise, in turn.
  const grain = document.getElementById('grain')
  const g = grain.getContext('2d')
  const noise = Array.from({ length: 6 }, (_, k) => {
    const img = g.createImageData(grain.width, grain.height)
    let s = 99 + k * 7919
    for (let i = 0; i < img.data.length; i += 4) {
      s = (s * 1664525 + 1013904223) >>> 0
      const v = s >>> 24
      img.data[i] = img.data[i + 1] = img.data[i + 2] = v
      img.data[i + 3] = 255
    }
    return img
  })

  function words(b, s) {
    const { scene } = b
    const start = scene.words ?? scene.from + 0.35
    const leave = scene.to - 0.55
    const last = scene.key === 'morning' ? END - 0.6 : leave
    const visible = s > start - 0.1 && s < scene.to + 0.2 && s < last + 0.6
    b.el.style.display = visible ? '' : 'none'
    if (!visible) return
    const gone = span(s, last, last + 0.55)
    const reveal = (k) => out(clamp((s - start - k) / 0.75))
    const show = (el, k, rise = 26) => {
      const r = reveal(k)
      el.style.opacity = r * (1 - gone)
      el.style.transform = `translateY(${(1 - r) * rise - gone * 18}px)`
      el.style.filter = `blur(${(1 - r) * 9 + gone * 7}px)`
    }
    if (b.at) show(b.at, 0)
    b.words.forEach((w, i) => show(w, 0.12 + i * 0.075))
    if (b.sub) show(b.sub, 0.25 + b.words.length * 0.075 + 0.2, 14)
    // Centre the block in the height.
    b.el.style.top = `${(H - b.el.offsetHeight) / 2 + (scene.side === 'center' ? -40 : 10)}px`
  }

  function render(s) {
    seconds = s
    const minutes = minutesAt(s)
    const t = clamp((minutes - START) / NIGHT)
    const wx = window.BiblionNight.weather(t)

    // Which scene, and the one before it, for the move between them.
    const i = Math.max(
      0,
      SCENES.findIndex((x) => s >= x.from && s < x.to),
    )
    const scene = SCENES[i === -1 ? SCENES.length - 1 : i]
    const prev = SCENES[Math.max(0, SCENES.indexOf(scene) - 1)]
    const move = scene === prev ? 1 : out(clamp((s - scene.from + 0.5) / 1.1))
    const a = PLACE[prev.side === 'center' ? 'left' : prev.side]
    const b = PLACE[scene.side === 'center' ? 'left' : scene.side]

    // The lamp: switched on early, its light leaning towards the screen.
    if (!lampSwitched && s >= 1.0) {
      night.switchOn()
      lampSwitched = true
    }
    const sx = mix(a.x, b.x, move) + SCREEN.w / 2
    night.lean(clamp(sx / W), 0.42)
    night.set(t)
    night.step(1 / FPS)

    // The screen: lit by the lamp, turned a little towards the words,
    // breathing slowly, and gone before dawn.
    const lit = span(s, 1.25, 3.4)
    const leave = span(s, SCREEN_GONE - 0.4, SCREEN_GONE + 0.9)
    const push = 1 + 0.035 * clamp((s - scene.from) / (scene.to - scene.from))
    const bob = Math.sin(s * 0.7) * 6
    const tilt = mix(a.turn, b.turn, move) + Math.sin(s * 0.45) * 0.8
    const blurMove = Math.sin(Math.PI * clamp((s - scene.from + 0.5) / 1.1)) * (scene === prev ? 0 : 3)
    screen.style.transform = `translate(${mix(a.x, b.x, move)}px, ${mix(a.y, b.y, move) + bob + leave * 60}px) rotateY(${tilt}deg) scale(${push * (1 - leave * 0.08)})`
    screen.style.opacity = 1 - leave
    screen.style.filter = `brightness(${mix(0.05, 0.96 + 0.04 * wx.lamp, lit)}) blur(${blurMove + leave * 10}px)`
    glow.style.background = `radial-gradient(120% 90% at ${tilt > 0 ? 85 : 15}% 0%, rgba(255,200,130,${0.35 * wx.lamp * lit}), rgba(0,0,0,0) 70%)`

    // The pictures in the screen, one after another.
    const order = SCENES.flatMap((x) => x.shots)
    let shown = 'home'
    for (const [name, at] of order) if (s >= at) shown = name
    const fade = (name) => {
      const k = order.findIndex(([n]) => n === name)
      const at = order[k][1]
      const next = order[k + 1]
      const inn = k === 0 ? 1 : span(s, at, at + 0.55)
      const outt = next ? span(s, next[1], next[1] + 0.55) : 0
      return inn * (1 - outt)
    }
    for (const [name, img] of images) img.style.opacity = fade(name)
    disc.style.opacity = images.get('audiobook').style.opacity
    disc.style.transform = `rotate(${(s - 22.4) * 150}deg)`
    void shown

    // Words.
    for (const block of blocks) words(block, s)
    promiseEls.forEach((el, k) => {
      const r = out(clamp((s - 45.6 - k * 0.8) / 0.8))
      const gone = span(s, 50.3, 50.9)
      el.style.opacity = r * (1 - gone)
      el.style.transform = `translateX(${(1 - r) * 30}px)`
      el.style.filter = `blur(${(1 - r) * 8 + gone * 6}px)`
    })

    // Morning: ink instead of paper, then the name.
    const day = wx.day
    const ink = mixColor('#ece3cf', '#2e2218', day)
    titles.style.color = ink
    promises.style.color = ink
    for (const block of blocks) {
      if (block.at) block.at.style.color = mixColor('#d9a24a', '#9a5a1c', day)
      if (block.sub) block.sub.style.color = mixColor('#cfc4ad', '#5a4632', day)
    }
    clock.textContent = label(minutes)
    clock.style.color = mixColor('#d9a24a', '#9a5a1c', day)
    clock.style.opacity = (0.9 * span(s, 1.0, 2.2)) * (1 - span(s, END - 0.4, END + 0.4))
    const e = out(clamp((s - END) / 1.2))
    end.style.opacity = e
    end.style.transform = `translateY(${(1 - e) * 24}px)`
    end.style.filter = `blur(${(1 - e) * 10}px)`

    g.putImageData(noise[Math.floor(s * FPS) % noise.length], 0, 0)
  }

  async function ready() {
    await document.fonts.ready
    await Promise.all([...images.values()].map((img) => img.decode().catch(() => {})))
  }

  window.film = {
    fps: FPS,
    length: LENGTH,
    ready,
    /** Draws frame `n`; frames must be asked for in order. */
    frame(n) {
      render(n / FPS)
    },
  }

  if (query.has('play')) {
    ready().then(() => {
      let n = 0
      const started = performance.now()
      const tick = () => {
        const want = Math.floor(((performance.now() - started) / 1000) * FPS)
        while (n <= want && n < LENGTH * FPS) window.film.frame(n++)
        if (n < LENGTH * FPS) requestAnimationFrame(tick)
      }
      tick()
    })
  } else if (query.has('at')) {
    // ?at=12.5 draws every frame up to that moment, to look at one.
    ready().then(() => {
      const last = Math.round(Number(query.get('at')) * FPS)
      for (let n = 0; n <= last; n++) window.film.frame(n)
      document.title = 'ready'
    })
  }
})()
