// Animations cost processor time on every frame, and on Linux WebKit paints
// them without the graphics card. So nothing moves while nobody is looking:
// `html.away` while the window is hidden or another window has the focus,
// and `html.idle` after a while without the mouse or the keyboard, which
// stills the decorative motion (stars, specks of light) but not spinners.

const IDLE_AFTER = 20_000

export function watchAttention(root: HTMLElement = document.documentElement): () => void {
  let timer = 0
  const away = () => root.classList.toggle('away', document.hidden || !document.hasFocus())
  const active = () => {
    if (root.classList.contains('idle')) root.classList.remove('idle')
    clearTimeout(timer)
    timer = window.setTimeout(() => root.classList.add('idle'), IDLE_AFTER)
  }
  const events = ['pointermove', 'pointerdown', 'keydown', 'wheel'] as const
  for (const e of events) window.addEventListener(e, active, { passive: true })
  window.addEventListener('blur', away)
  window.addEventListener('focus', away)
  document.addEventListener('visibilitychange', away)
  away()
  active()
  return () => {
    clearTimeout(timer)
    for (const e of events) window.removeEventListener(e, active)
    window.removeEventListener('blur', away)
    window.removeEventListener('focus', away)
    document.removeEventListener('visibilitychange', away)
    root.classList.remove('away', 'idle')
  }
}
