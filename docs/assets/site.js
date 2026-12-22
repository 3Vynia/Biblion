// The page's night: the lamp comes on once, and scrolling moves the hour.
// Each section names its hour; between two of them the clock runs evenly.
(function () {
  'use strict'
  const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  const canvas = document.getElementById('night')
  const clock = document.querySelector('.clock time')
  const sections = [...document.querySelectorAll('[data-hour]')]
  const START = 21 * 60 + 30
  const LENGTH = 9.5 * 60

  // Minutes after midnight of the evening, past midnight going on.
  const minutes = (hhmm) => {
    const [h, m] = hhmm.split(':').map(Number)
    const v = h * 60 + m
    return v < 12 * 60 ? v + 24 * 60 : v
  }
  const label = (v) => {
    const m = Math.round(v) % (24 * 60)
    return `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`
  }

  const night = window.BiblionNight && canvas.getContext ? window.BiblionNight.Night(canvas, { lampOn: reduce ? 1 : 0 }) : null

  function hourNow() {
    const mid = window.scrollY + window.innerHeight * 0.55
    const marks = sections.map((s) => [s.getBoundingClientRect().top + window.scrollY, minutes(s.dataset.hour)])
    if (mid <= marks[0][0]) return marks[0][1]
    for (let i = 0; i < marks.length - 1; i++) {
      const [y0, m0] = marks[i]
      const [y1, m1] = marks[i + 1]
      if (mid < y1) return m0 + ((m1 - m0) * (mid - y0)) / (y1 - y0)
    }
    // The last screens of the page are the morning.
    const end = document.documentElement.scrollHeight - window.innerHeight
    return window.scrollY >= end - 2 ? START + LENGTH : marks[marks.length - 1][1]
  }

  let queued = false
  function update() {
    queued = false
    const m = hourNow()
    const t = Math.min(1, Math.max(0, (m - START) / LENGTH))
    clock.textContent = label(m)
    document.documentElement.style.setProperty('--t', t.toFixed(4))
    document.documentElement.classList.toggle('morning', t > 0.9)
    if (night) night.set(t)
  }
  window.addEventListener(
    'scroll',
    () => {
      if (!queued) {
        queued = true
        requestAnimationFrame(update)
      }
    },
    { passive: true },
  )
  window.addEventListener('resize', update)
  update()

  if (!night) return
  if (reduce) return // one still night, redrawn as you scroll

  night.start()
  // The one thing that moves by itself: the lamp comes on.
  setTimeout(() => {
    night.switchOn()
    document.documentElement.classList.add('lit')
  }, 500)
  document.addEventListener('visibilitychange', () => (document.hidden ? night.stop() : night.start()))
})()
