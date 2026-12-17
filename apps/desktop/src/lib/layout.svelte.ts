import { ui } from './uiSettings.svelte'

/** Below this window width the sidebar keeps to its icons. */
export const NARROW = 900

const query = typeof matchMedia === 'undefined' ? null : matchMedia(`(max-width: ${NARROW}px)`)

/**
 * How the window is laid out. In a narrow window the sidebar folds to icons
 * by itself, without touching the saved choice; opening it there lasts until
 * the window is wide again.
 */
class Layout {
  narrow = $state(query?.matches ?? false)
  #openAnyway = $state(false)

  constructor() {
    query?.addEventListener('change', (e) => {
      this.narrow = e.matches
      this.#openAnyway = false
    })
  }

  get sidebarCollapsed(): boolean {
    return this.narrow ? !this.#openAnyway : ui.value.sidebarCollapsed
  }

  /** Asks for the library-wide search (the bar may be hidden). */
  searchCalls = $state(0)

  callSearch() {
    this.searchCalls++
  }

  toggleSidebar() {
    if (this.narrow) this.#openAnyway = !this.#openAnyway
    else ui.update({ sidebarCollapsed: !ui.value.sidebarCollapsed })
  }
}

export const layout = new Layout()
