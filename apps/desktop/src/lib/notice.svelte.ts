// Short messages at the bottom of the window, with one thing to do at most.

export interface Notice {
  text: string
  action?: { label: string; run: () => void }
}

class Notices {
  current = $state<Notice | null>(null)
  #timer: ReturnType<typeof setTimeout> | undefined

  say(text: string, action?: Notice['action']) {
    this.current = { text, action }
    clearTimeout(this.#timer)
    // Longer when there is something to decide.
    this.#timer = setTimeout(() => (this.current = null), action ? 12_000 : 5000)
  }

  act() {
    const run = this.current?.action?.run
    this.dismiss()
    run?.()
  }

  dismiss() {
    clearTimeout(this.#timer)
    this.current = null
  }
}

export const notices = new Notices()
