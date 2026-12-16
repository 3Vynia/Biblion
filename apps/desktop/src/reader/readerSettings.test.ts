import { describe, expect, it } from 'vitest'
import { DEFAULT_SETTINGS, formatMinutes, GROUPS, lightFilter, normalizeSettings, pagedPatch, pageFilter, pagedSettings, readerCss, rendererAttributes, themeOf } from './readerSettings'

describe('normalizeSettings', () => {
  it('returns the defaults for missing or broken values', () => {
    expect(normalizeSettings(undefined)).toEqual(DEFAULT_SETTINGS)
    expect(normalizeSettings('nonsense')).toEqual(DEFAULT_SETTINGS)
    expect(normalizeSettings({ theme: 'neon', fontSize: 'big', flow: 3 })).toEqual(DEFAULT_SETTINGS)
  })

  it('keeps valid values and clamps numbers', () => {
    const s = normalizeSettings({ theme: 'night', fontSize: 999, lineHeight: 0.2, justify: false, spread: 'single' })
    expect(s.theme).toBe('night')
    expect(s.fontSize).toBe(250)
    expect(s.lineHeight).toBe(1)
    expect(s.justify).toBe(false)
    expect(s.spread).toBe('single')
  })

  it('keeps comic preferences', () => {
    const s = normalizeSettings({ comicMode: 'strip', comicFit: 'width', comicSpread: 'single', comicDirection: 'rtl' })
    expect(s).toMatchObject({ comicMode: 'strip', comicFit: 'width', comicSpread: 'single', comicDirection: 'rtl' })
    expect(normalizeSettings({ comicDirection: 'up' }).comicDirection).toBe('ltr')
  })

  it('gives each kind of book what they all shared before', () => {
    const before = normalizeSettings({ theme: 'night', comicMode: 'strip', comicFit: 'width', comicDirection: 'rtl' })
    expect(before).toMatchObject({ theme: 'night', comicTheme: 'night', scanTheme: 'night', pdfTheme: 'night', scanMode: 'strip', scanFit: 'width', scanDirection: 'ltr' })
    // Once saved, each one goes its own way.
    const after = normalizeSettings({ ...before, theme: 'sepia', comicMode: 'pages', pdfBrightness: 999 })
    expect(after).toMatchObject({ theme: 'sepia', comicTheme: 'night', pdfTheme: 'night', comicMode: 'pages', scanMode: 'strip', pdfBrightness: 130 })
    expect(normalizeSettings(after)).toEqual(after)
  })

  it('keeps the colour of the pages apart from the background', () => {
    const s = normalizeSettings({ theme: 'night', pdfColor: 'ink', comicColor: 'green' })
    expect(s).toMatchObject({ pdfTheme: 'night', pdfColor: 'ink', comicColor: 'original', scanColor: 'original' })
    expect(normalizeSettings({ theme: 'sepia' })).toMatchObject({ pdfTheme: 'sepia', comicTheme: 'night' })
    expect(pageFilter('original', 100)).toBe('none')
    expect(pageFilter('ink', 90)).toBe('grayscale(1) contrast(1.2) brightness(90%)')
  })

  it('reads and writes the settings of comics and scans apart', () => {
    const s = normalizeSettings({ ...DEFAULT_SETTINGS, ...pagedPatch('scan', { mode: 'strip', stripWidth: 'full' }) })
    expect(pagedSettings(s, 'scan')).toMatchObject({ mode: 'strip', stripWidth: 'full' })
    expect(pagedSettings(s, 'comic')).toMatchObject({ mode: 'pages', stripWidth: 'normal' })
    const all = Object.values(GROUPS).flat()
    expect(new Set(all).size).toBe(all.length)
    expect(all.sort()).toEqual(Object.keys(DEFAULT_SETTINGS).sort())
  })

  it('rounds the line height to one decimal', () => {
    expect(normalizeSettings({ lineHeight: 1.5000000001 }).lineHeight).toBe(1.5)
    expect(normalizeSettings({ fontSize: Number.NaN }).fontSize).toBe(100)
  })
})

describe('rendererAttributes', () => {
  it('maps layout options to paginator attributes', () => {
    expect(rendererAttributes(DEFAULT_SETTINGS, 1400)).toMatchObject({ flow: 'paginated', 'max-column-count': '2', gap: '6%' })
    const scrolled = rendererAttributes({ ...DEFAULT_SETTINGS, flow: 'scrolled', spread: 'single', marginSize: 10 }, 1400)
    expect(scrolled).toMatchObject({ flow: 'scrolled', 'max-column-count': '1', gap: '10%', margin: '0px' })
  })

  it('only shows two pages when there is room for two comfortable columns', () => {
    expect(rendererAttributes(DEFAULT_SETTINGS, 950)['max-column-count']).toBe('1')
    expect(rendererAttributes(DEFAULT_SETTINGS, 1200)['max-column-count']).toBe('2')
  })
})

describe('readerCss', () => {
  it('keeps the book font unless another one is chosen', () => {
    expect(readerCss(DEFAULT_SETTINGS)).not.toContain('font-family')
    expect(readerCss({ ...DEFAULT_SETTINGS, font: 'serif' })).toContain('font-family: ')
  })

  it('applies size, spacing, alignment and theme colours', () => {
    const css = readerCss({ ...DEFAULT_SETTINGS, fontSize: 130, lineHeight: 1.8, justify: false, theme: 'sepia' })
    expect(css).toContain('font-size: 130%')
    expect(css).toContain('line-height: 1.8')
    expect(css).toContain('text-align: start')
    expect(css).toContain('#f3e9d2')
  })

  it('forces readable colours only in dark themes', () => {
    expect(readerCss(DEFAULT_SETTINGS)).not.toContain('body *:not(a)')
    expect(readerCss({ ...DEFAULT_SETTINGS, theme: 'night' })).toContain('body *:not(a)')
  })
})

describe('formatMinutes', () => {
  it('formats short and long durations', () => {
    expect(formatMinutes(0)).toBe('')
    expect(formatMinutes(undefined)).toBe('')
    expect(formatMinutes(0.4)).toBe('1 min')
    expect(formatMinutes(42)).toBe('42 min')
    expect(formatMinutes(125)).toBe('2 h 05 min')
  })
})

describe('the finer settings of text', () => {
  it('turns the old margin names into a size, and keeps numbers on their steps', () => {
    expect(normalizeSettings({ margin: 'wide' }).marginSize).toBe(10)
    expect(normalizeSettings({ margin: 'narrow', marginSize: 14 }).marginSize).toBe(14)
    const s = normalizeSettings({ fontWeight: 433, letterSpacing: 0.0333, maxWidth: 9999, indent: -2, warmth: 47 })
    expect(s).toMatchObject({ fontWeight: 450, letterSpacing: 0.03, maxWidth: 1600, indent: 0, warmth: 45 })
  })

  it('only keeps real colours and a harmless font name', () => {
    expect(normalizeSettings({ customBg: 'red', customFg: '#ABCDEF' })).toMatchObject({ customBg: DEFAULT_SETTINGS.customBg, customFg: '#abcdef' })
    const css = readerCss({ ...DEFAULT_SETTINGS, font: 'custom', customFont: 'Evil"; } body { x' })
    expect(css).toContain('font-family: "Evil  body  x", ')
  })

  it('makes a theme of one’s own from two colours', () => {
    const light = themeOf('custom', { customBg: '#fdf6e3', customFg: '#333333' })
    expect(light).toMatchObject({ bg: '#fdf6e3', fg: '#333333', dark: false })
    expect(themeOf('custom', DEFAULT_SETTINGS).dark).toBe(true)
    expect(readerCss({ ...DEFAULT_SETTINGS, theme: 'custom', customBg: '#fdf6e3' })).toContain('background: #fdf6e3')
  })

  it('writes spacing only when asked', () => {
    expect(readerCss(DEFAULT_SETTINGS)).not.toMatch(/letter-spacing|text-indent|font-weight/)
    const css = readerCss({ ...DEFAULT_SETTINGS, letterSpacing: 0.05, ownParagraphs: true, indent: 2, fontWeight: 500 })
    expect(css).toContain('letter-spacing: 0.05em')
    expect(css).toContain('text-indent: 2em')
    expect(css).toContain('font-weight: 500')
  })

  it('sets the width, margins and page slide of the book', () => {
    expect(rendererAttributes({ ...DEFAULT_SETTINGS, maxWidth: 900, marginSize: 12 }, 800)).toMatchObject({ 'max-inline-size': '900px', gap: '12%', animated: '' })
    expect(rendererAttributes({ ...DEFAULT_SETTINGS, animated: false }, 800)).not.toHaveProperty('animated')
  })

  it('makes the light warmer and dimmer, and the pages more contrasted', () => {
    expect(lightFilter(0, 100)).toBe('none')
    expect(lightFilter(50, 90)).toContain('sepia(30%)')
    expect(lightFilter(50, 90)).toContain('brightness(90%)')
    expect(pageFilter('original', 100, 120)).toBe('contrast(120%)')
  })
})
