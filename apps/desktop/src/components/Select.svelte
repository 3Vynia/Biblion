<script lang="ts" module>
  export interface Option<V> {
    value: V
    label: string
    /** A second, quieter line. */
    hint?: string
    /** Its own language, for names of languages. */
    lang?: string
  }
</script>

<script lang="ts" generics="T extends string | number">
  // One choice from a list, drawn in the app's own colours instead of the
  // system's: the whole name is always seen, and it works with the keyboard
  // as a list box should (arrows, Home, End, Enter, Escape, typing).
  import { tick } from 'svelte'
  import Icon from './Icon.svelte'

  interface Props {
    value: T
    options: Option<T>[]
    /** Said to screen readers; also shown before the value when `inline`. */
    label: string
    /** The label sits inside the button: "Sort: Title". */
    inline?: boolean
    disabled?: boolean
    /** Small, for bars and panels. */
    compact?: boolean
    id?: string
    onchange: (value: T) => void
  }

  let { value, options, label, inline = false, disabled = false, compact = false, id, onchange }: Props = $props()

  const uid = `sel${Math.random().toString(36).slice(2, 9)}`
  let open = $state(false)
  let active = $state(0)
  let button = $state<HTMLButtonElement>()
  let list = $state<HTMLUListElement>()
  let place = $state({ left: 0, top: 0, width: 0, up: false, max: 320 })
  /** The colours where it is: the app's, or a reader's. */
  let colors = $state('')
  let typed = ''
  let typedAt = 0

  const current = $derived(options.find((o) => o.value === value))

  function measure() {
    if (!button) return
    const r = button.getBoundingClientRect()
    const below = innerHeight - r.bottom - 12
    const above = r.top - 12
    const want = Math.min(340, options.length * 36 + 12)
    const up = below < want && above > below
    place = { left: Math.min(r.left, innerWidth - Math.max(r.width, 180) - 8), top: up ? r.top - 6 : r.bottom + 6, width: r.width, up, max: Math.max(120, Math.min(340, up ? above : below)) }
  }

  async function show() {
    if (disabled || open) return
    measure()
    const cs = getComputedStyle(button!)
    const pick = (a: string, b: string) => cs.getPropertyValue(a).trim() || cs.getPropertyValue(b).trim()
    colors = `--s-bg:${pick('--r-bg', '--surface')};--s-fg:${pick('--r-fg', '--text')};--s-border:${pick('--r-border', '--border')};--s-accent:${pick('--r-link', '--accent')};--s-muted:${pick('--r-muted', '--muted')}`
    active = Math.max(0, options.findIndex((o) => o.value === value))
    open = true
    await tick()
    list?.focus({ preventScroll: true })
    reveal(active)
  }

  function hide(refocus = true) {
    if (!open) return
    open = false
    if (refocus) button?.focus()
  }

  function choose(i: number) {
    const o = options[i]
    hide()
    if (o && o.value !== value) onchange(o.value)
  }

  /** Scrolls the list alone, never the page behind it. */
  function reveal(i: number) {
    const item = list?.querySelector<HTMLElement>(`[data-i="${i}"]`)
    if (!list || !item) return
    if (item.offsetTop < list.scrollTop) list.scrollTop = item.offsetTop - 5
    else if (item.offsetTop + item.offsetHeight > list.scrollTop + list.clientHeight) list.scrollTop = item.offsetTop + item.offsetHeight - list.clientHeight + 5
  }

  function move(i: number) {
    active = Math.max(0, Math.min(options.length - 1, i))
    reveal(active)
  }

  function onListKey(e: KeyboardEvent) {
    const keys: Record<string, () => void> = {
      ArrowDown: () => move(active + 1),
      ArrowUp: () => move(active - 1),
      Home: () => move(0),
      End: () => move(options.length - 1),
      PageDown: () => move(active + 8),
      PageUp: () => move(active - 8),
      Enter: () => choose(active),
      ' ': () => choose(active),
      Escape: () => hide(),
      Tab: () => hide(false),
    }
    const run = keys[e.key]
    if (run) {
      if (e.key !== 'Tab') e.preventDefault()
      e.stopPropagation()
      run()
      return
    }
    // Typing jumps to the first that starts with what was typed.
    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const now = performance.now()
      typed = (now - typedAt < 700 ? typed : '') + e.key.toLowerCase()
      typedAt = now
      const from = typed.length === 1 ? active + 1 : active
      const order = [...options.keys()].map((k) => (k + from) % options.length)
      const hit = order.find((k) => options[k].label.toLowerCase().startsWith(typed))
      if (hit !== undefined) move(hit)
    }
  }

  function onButtonKey(e: KeyboardEvent) {
    if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(e.key)) {
      e.preventDefault()
      void show()
    }
  }

  /** The list lives at the end of the page, above everything else. */
  function portal(node: HTMLElement) {
    document.body.append(node)
    return { destroy: () => node.remove() }
  }

  $effect(() => {
    if (!open) return
    const away = (e: PointerEvent) => {
      if (!list?.contains(e.target as Node) && !button?.contains(e.target as Node)) hide(false)
    }
    // The list follows its button when what holds it scrolls, and closes once
    // the button is out of sight. Scrolling anything else leaves it be.
    const moved = (e: Event) => {
      const t = e.target
      if (!button || !(t === document || (t instanceof Node && t.contains(button)))) return
      const r = button.getBoundingClientRect()
      if (r.bottom < 0 || r.top > innerHeight) hide(false)
      else measure()
    }
    const close = () => hide(false)
    addEventListener('pointerdown', away, true)
    addEventListener('scroll', moved, true)
    addEventListener('resize', close)
    return () => {
      removeEventListener('pointerdown', away, true)
      removeEventListener('scroll', moved, true)
      removeEventListener('resize', close)
    }
  })
</script>

<button
  bind:this={button}
  {id}
  type="button"
  class="select"
  class:compact
  class:open
  role="combobox"
  aria-label={label}
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls={uid}
  {disabled}
  onclick={() => (open ? hide() : show())}
  onkeydown={onButtonKey}
>
  {#if inline}<span class="inline-label">{label}</span>{/if}
  <span class="value" lang={current?.lang}>{current?.label ?? ''}</span>
  <span class="chevron" aria-hidden="true"><Icon name="chevronRight" size={14} /></span>
</button>

{#if open}
  <ul
    use:portal
    bind:this={list}
    id={uid}
    class="options"
    class:up={place.up}
    role="listbox"
    aria-label={label}
    tabindex="-1"
    style={colors}
    aria-activedescendant="{uid}-{active}"
    style:left="{place.left}px"
    style:top="{place.top}px"
    style:min-width="{place.width}px"
    style:max-height="{place.max}px"
    onkeydown={onListKey}
  >
    {#each options as o, i (o.value)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id="{uid}-{i}"
        data-i={i}
        role="option"
        aria-selected={o.value === value}
        class:active={i === active}
        lang={o.lang}
        onpointermove={() => (active = i)}
        onclick={() => choose(i)}
      >
        <span class="tick" aria-hidden="true">{#if o.value === value}<Icon name="check" size={14} />{/if}</span>
        <span class="words"><span>{o.label}</span>{#if o.hint}<small>{o.hint}</small>{/if}</span>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .select {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
    padding: 7px 10px 7px 12px;
    border: 1px solid var(--r-border, var(--border));
    border-radius: 10px;
    background: var(--r-bg, var(--surface));
    color: var(--r-fg, var(--text));
    font-size: 13px;
    text-align: left;
    transition:
      border-color 0.2s ease,
      box-shadow 0.2s ease;
  }

  .select:hover:not(:disabled) {
    border-color: color-mix(in srgb, var(--r-link, var(--accent)) 45%, var(--r-border, var(--border)));
  }

  .select.open,
  .select:focus-visible {
    border-color: var(--r-link, var(--accent));
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--r-link, var(--accent)) 22%, transparent);
    outline: none;
  }

  .compact {
    padding: 5px 8px 5px 10px;
    font-size: 12.5px;
  }

  .inline-label {
    color: var(--r-muted, var(--muted));
    white-space: nowrap;
  }

  .value {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chevron {
    display: grid;
    color: var(--r-muted, var(--muted));
    rotate: 90deg;
    transition: rotate 0.2s ease;
  }

  .open .chevron {
    rotate: -90deg;
  }

  .options {
    position: fixed;
    z-index: 500;
    max-width: min(360px, calc(100vw - 16px));
    margin: 0;
    padding: 5px;
    overflow-y: auto;
    border: 1px solid var(--s-border, var(--border));
    border-radius: 12px;
    background: var(--s-bg, var(--surface));
    color: var(--s-fg, var(--text));
    list-style: none;
    box-shadow:
      0 18px 40px rgb(0 0 0 / 0.22),
      0 2px 6px rgb(0 0 0 / 0.1);
    outline: none;
    transform-origin: top center;
    animation: drop 0.16s cubic-bezier(0.2, 0.8, 0.2, 1);
  }

  .options.up {
    transform: translateY(-100%);
    transform-origin: bottom center;
    animation-name: lift;
  }

  @keyframes drop {
    from {
      opacity: 0;
      scale: 0.97;
      translate: 0 -4px;
    }
  }

  @keyframes lift {
    from {
      opacity: 0;
      scale: 0.97;
      translate: 0 4px;
    }
  }

  li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 7px 12px 7px 6px;
    border-radius: 8px;
    font-size: 13px;
    white-space: nowrap;
    cursor: pointer;
  }

  li.active {
    background: color-mix(in srgb, var(--s-accent, var(--accent)) 14%, transparent);
  }

  li[aria-selected='true'] {
    color: var(--s-accent, var(--accent));
    font-weight: 600;
  }

  .tick {
    display: grid;
    place-items: center;
    flex: none;
    width: 18px;
  }

  .words {
    display: flex;
    flex-direction: column;
  }

  small {
    color: var(--s-muted, var(--muted));
    font-size: 11.5px;
    font-weight: 400;
  }

  @media (prefers-reduced-motion: reduce) {
    .options,
    .chevron {
      animation: none;
      transition: none;
    }
  }
</style>
