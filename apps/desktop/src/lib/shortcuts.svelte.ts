// Keyboard shortcuts: the list shown in the help sheet and in Settings, and
// the few that work everywhere (help, full screen, ambience).

import { msg, tr } from './i18n.svelte'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ambience } from './ambience/store.svelte'

export interface Shortcut {
  keys: string[][] // alternatives, each a chord: [['Ctrl', 'F'], ['/']]
  label: string
}

export interface ShortcutGroup {
  title: string
  items: Shortcut[]
}

// "Ctrl+F" → ['Ctrl', 'F']; a "+" key stays whole ("Ctrl++" → ['Ctrl', '+']).
export const k = (...alternatives: string[]) => alternatives.map((a) => a.split(/\+(?=.)/))

/** Keys with a name of their own in some languages. */
export const KEY_NAMES: Record<string, string> = {
  Home: msg('Home||key'),
  End: msg('End||key'),
  Space: msg('Space||key'),
  PgUp: msg('PgUp||key'),
  PgDn: msg('PgDn||key'),
  Enter: msg('Enter||key'),
  Shift: msg('Shift||key'),
}

export const SHORTCUTS: ShortcutGroup[] = [
  {
    title: msg('Everywhere'),
    items: [
      { keys: k('?', 'F1'), label: msg('Show keyboard shortcuts') },
      { keys: k('F11'), label: msg('Full screen') },
      { keys: k('Ctrl+M'), label: msg('Play or pause the ambience') },
    ],
  },
  {
    title: msg('Library'),
    items: [
      { keys: k('Ctrl+F', '/'), label: msg('Search this screen') },
      { keys: k('Ctrl+K'), label: msg('Search the whole library') },
      { keys: k('Ctrl+B'), label: msg('Show or hide the sidebar') },
      { keys: k('Ctrl+1'), label: msg('Home') },
      { keys: k('Ctrl+2'), label: msg('Books') },
      { keys: k('Ctrl+3'), label: msg('Reading now') },
      { keys: k('Ctrl+4'), label: msg('Favourites') },
      { keys: k('Ctrl+5'), label: msg('Notes') },
      { keys: k('Ctrl+6'), label: msg('Reading stats') },
      { keys: k('Ctrl+7'), label: msg('Authors') },
      { keys: k('Ctrl+8'), label: msg('Collections') },
      { keys: k('Ctrl+9'), label: msg('Audiobooks') },
      { keys: k('Ctrl+,'), label: msg('Settings') },
      { keys: k('Alt+←', 'Esc'), label: msg('Back') },
    ],
  },
  {
    title: msg('Book grid'),
    items: [
      { keys: k('←', '→', '↑', '↓'), label: msg('Move between books') },
      { keys: k('Home', 'End'), label: msg('First or last book') },
      { keys: k('PgUp', 'PgDn'), label: msg('A screen up or down') },
      { keys: k('Space'), label: msg('Show details') },
      { keys: k('Enter'), label: msg('Read') },
      { keys: k('Ctrl+A'), label: msg('Select every book') },
      { keys: k('Ctrl+click'), label: msg('Select one more book') },
      { keys: k('Shift+click'), label: msg('Select up to this book') },
    ],
  },
  {
    title: msg('Reading'),
    items: [
      { keys: k('←', '→'), label: msg('Previous or next page') },
      { keys: k('Space', 'Shift+Space'), label: msg('Next or previous page') },
      { keys: k('Home', 'End'), label: msg('Start or end of the book') },
      { keys: k('[', ']'), label: msg('Previous or next chapter') },
      { keys: k('Alt+←'), label: msg('Back after following a link') },
      { keys: k('T'), label: msg('Contents') },
      { keys: k('N'), label: msg('Highlights and bookmarks') },
      { keys: k('B'), label: msg('Bookmark this page') },
      { keys: k('S'), label: msg('Mark an area (PDF and comics)') },
      { keys: k('Ctrl+F'), label: msg('Search in the book') },
      { keys: k('G'), label: msg('Go to page') },
      { keys: k('A'), label: msg('Reading settings') },
      { keys: k('L'), label: msg('Read aloud (Space to pause)') },
      { keys: k('M'), label: msg('Ambience panel') },
      { keys: k('Ctrl++', 'Ctrl+-'), label: msg('Bigger or smaller text (zoom in PDFs)') },
      { keys: k('Ctrl+0'), label: msg('Reset text size (fit width in PDFs)') },
      { keys: k('H'), label: msg('Hide or show the bars') },
      { keys: k('Esc'), label: msg('Close a panel, then the book') },
    ],
  },
  {
    title: msg('Listening'),
    items: [
      { keys: k('Space'), label: msg('Play or pause') },
      { keys: k('←', '→'), label: msg('Back 15 or forward 30 seconds') },
      { keys: k('[', ']'), label: msg('Previous or next chapter') },
      { keys: k('-', '+'), label: msg('Slower or faster') },
      { keys: k('B'), label: msg('Bookmark this moment') },
      { keys: k('Esc'), label: msg('Back to the library (the book keeps playing)') },
    ],
  },
]

/** True while typing in a field: single-key shortcuts must not fire. */
export function typing(e: KeyboardEvent): boolean {
  const t = e.target as HTMLElement | null
  return !!t?.closest?.('input, select, textarea, [contenteditable="true"]')
}

/** A plain key, without Ctrl, Alt or Meta (Shift is allowed for "?"). */
export const plain = (e: KeyboardEvent) => !e.ctrlKey && !e.metaKey && !e.altKey

class Help {
  open = $state(false)
}
export const shortcutsHelp = new Help()

export async function toggleFullscreen() {
  try {
    const w = getCurrentWindow()
    await w.setFullscreen(!(await w.isFullscreen()))
  } catch {
    // Browsers (the dev harness): the page's own full screen.
    if (document.fullscreenElement) await document.exitFullscreen()
    else await document.documentElement.requestFullscreen?.()
  }
}

/**
 * Shortcuts that work on every screen, the readers included. Returns true
 * when the key was used (and its default prevented).
 */
export function handleGlobalKey(e: KeyboardEvent): boolean {
  const ctrl = e.ctrlKey || e.metaKey
  // While the help sheet is open it takes every key; Esc, ? or F1 close it.
  if (shortcutsHelp.open) {
    if (e.key === 'Escape' || e.key === '?' || e.key === 'F1') shortcutsHelp.open = false
    if (e.key !== 'Tab') e.preventDefault()
    return true
  }
  let used = true
  if (e.key === 'F1' || (e.key === '?' && plain(e) && !typing(e))) shortcutsHelp.open = !shortcutsHelp.open
  else if (e.key === 'F11') void toggleFullscreen()
  else if (ctrl && !e.shiftKey && (e.key === 'm' || e.key === 'M')) void ambience.toggle()
  else used = false
  if (used) e.preventDefault()
  return used
}
