import { describe, expect, it } from 'vitest'
import { DEFAULT_UI, normalizeUi } from './uiSettings.svelte'

describe('normalizeUi', () => {
  it('falls back to defaults for missing or invalid values', () => {
    expect(normalizeUi(null)).toEqual(DEFAULT_UI)
    expect(normalizeUi({ theme: 'neon', accent: 'gold', coverSize: 5, effects: 'loud' })).toEqual(DEFAULT_UI)
  })

  it('keeps the listening speed in range and in steps', () => {
    expect([0.1, 1.15, 1.4999, 9, NaN, '2'].map((listenSpeed) => normalizeUi({ listenSpeed }).listenSpeed)).toEqual([0.5, 1.15, 1.5, 3, 1, 1])
  })

  it('keeps online lookups off unless chosen', () => {
    expect(normalizeUi({ onlineDictionary: true }).onlineWords).toBe(false)
    expect(normalizeUi({ onlineWords: true }).onlineWords).toBe(true)
  })

  it('keeps pinned sections that exist, once each', () => {
    expect(normalizeUi({ pinned: ['manga', 'nowhere', 'manga', 'home', 'reading'] }).pinned).toEqual(['manga', 'reading'])
    expect(normalizeUi({ pinned: 'manga' }).pinned).toEqual([])
  })

  it('keeps valid values', () => {
    const v = normalizeUi({ theme: 'dark', accent: 'teal', sidebarCollapsed: true, coverSize: 'large', scanOnStartup: false })
    expect(v).toMatchObject({ theme: 'dark', accent: 'teal', sidebarCollapsed: true, coverSize: 'large', scanOnStartup: false })
  })
})

describe('effects', () => {
  it('turns the old animations switch into a level', () => {
    expect(normalizeUi({ animations: false }).effects).toBe('none')
    expect(normalizeUi({ animations: true }).effects).toBe('full')
    expect(normalizeUi({ effects: 'subtle', animations: false }).effects).toBe('subtle')
  })
})
