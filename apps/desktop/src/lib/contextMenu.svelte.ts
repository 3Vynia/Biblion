// The menu of the right button (or the menu key): one at a time, drawn by
// ContextMenu.svelte. Anything can ask for it with its own entries.

import type { IconName } from '../components/Icon.svelte'

export interface MenuItem {
  label: string
  icon?: IconName
  /** Red, for what removes something. */
  danger?: boolean
  disabled?: boolean
  /** Ticked or not, for entries that switch something. */
  checked?: boolean
  run?: () => unknown
  /** More entries, shown in place of these. */
  more?: () => MenuEntry[] | Promise<MenuEntry[]>
}

/** An entry, or a line between groups. */
export type MenuEntry = MenuItem | null

export interface Menu {
  x: number
  y: number
  title: string
  items: MenuEntry[]
  /** It grows upwards from `y`. */
  above?: boolean
}

class ContextMenuState {
  current = $state.raw<Menu | null>(null)

  /** Opens above a button. */
  openAt(el: HTMLElement, title: string, items: MenuEntry[]) {
    const box = el.getBoundingClientRect()
    this.current = { x: box.left, y: box.top - 6, title, items, above: true }
  }

  /** Opens at the pointer; or beside the element, from the keyboard. */
  open(e: MouseEvent, title: string, items: MenuEntry[]) {
    e.preventDefault()
    e.stopPropagation()
    let { clientX: x, clientY: y } = e
    const box = (e.currentTarget as HTMLElement | null)?.getBoundingClientRect()
    if (box && x === 0 && y === 0) {
      x = box.left + 24
      y = box.top + 24
    }
    this.current = { x, y, title, items }
  }

  close() {
    this.current = null
  }
}

export const contextMenu = new ContextMenuState()
