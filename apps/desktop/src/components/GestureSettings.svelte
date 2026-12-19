<script lang="ts">
  // What the touchpad and the mouse do, in the library and in books, with a
  // place to try them: every touchpad is different.
  import { REACH, wheelGesture, zoomGesture, type Edges, type GestureSettings, type Reach, type SideButtons } from '../lib/gestures'
  import { msg, tr } from '../lib/i18n.svelte'
  import { ui } from '../lib/uiSettings.svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import Select from './Select.svelte'
  import SettingRow from './SettingRow.svelte'
  import Switch from './Switch.svelte'

  const g = $derived(ui.value.gestures)
  const set = (patch: Partial<GestureSettings>) => ui.update({ gestures: { ...g, ...patch } })

  const REACHES: { value: Reach; label: string }[] = [
    { value: 'short', label: msg('Short') },
    { value: 'normal', label: msg('Normal') },
    { value: 'long', label: msg('Long') },
  ]
  const EDGES: { value: Edges; label: string }[] = [
    { value: 'off', label: msg('Nothing') },
    { value: 'narrow', label: msg('Only close to the edge') },
    { value: 'normal', label: msg('Normal') },
    { value: 'wide', label: msg('Nearly half the page') },
  ]
  const SIDES: { value: SideButtons; label: string }[] = [
    { value: 'pages', label: msg('Turn the page') },
    { value: 'close', label: msg('Back to the library') },
    { value: 'off', label: msg('Nothing') },
  ]

  // ── The place to try them ──
  let pulled = $state(0)
  let seen = $state<{ text: string; icon: IconName } | null>(null)
  let turn = $state(0)
  const say = (text: string, icon: IconName) => {
    seen = { text, icon }
    turn++
  }
  const way = (n: number) => (g.reverse ? -n : n)
  const swipe = wheelGesture({
    far: (axis) => (axis === 'x' ? REACH[g.reach] : REACH[g.reach] / 3),
    takes: () => true,
    pull: (axis, part) => (pulled = axis === 'x' ? way(part) : 0),
    fire: (axis, dir) => {
      const back = (axis === 'x' ? way(dir) : dir) < 0
      if (axis === 'x') say(back ? tr('Two fingers: back') : tr('Two fingers: forward'), back ? 'chevronLeft' : 'chevronRight')
      else say(back ? tr('Previous page') : tr('Next page'), back ? 'chevronLeft' : 'chevronRight')
    },
  })
  const zoom = zoomGesture((dir) => say(dir > 0 ? tr('Larger') : tr('Smaller'), dir > 0 ? 'plus' : 'minus'))

  function onwheel(e: WheelEvent) {
    e.preventDefault()
    e.stopPropagation()
    if (e.ctrlKey) zoom(e)
    else swipe(e)
  }

  function onmouseup(e: MouseEvent) {
    if (e.button !== 3 && e.button !== 4) return
    e.preventDefault()
    e.stopPropagation()
    say(e.button === 3 ? tr('Side button: back') : tr('Side button: forward'), e.button === 3 ? 'chevronLeft' : 'chevronRight')
  }
</script>

<!-- Only wheel and side buttons matter here; there is nothing to press. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="try" data-own-gestures role="group" aria-label={tr('Try your gestures here')} onwheelcapture={onwheel} {onmouseup}>
  <div class="track" style:--pull="{Math.max(-1, Math.min(1, pulled)) * 46}%"><span></span></div>
  {#key turn}
    <p class:seen aria-live="polite">
      {#if seen}<Icon name={seen.icon} size={18} /> {seen.text}{:else}{tr('Try your gestures here')}{/if}
    </p>
  {/key}
  <small>{tr('Slide two fingers, scroll, pinch or press the side buttons of the mouse. Nothing else moves.')}</small>
</div>

<div class="card">
  <SettingRow label={tr('How far to slide')} description={tr('Shorter answers sooner; longer avoids doing it by accident.')}>
    <Select label={tr('How far to slide')} value={g.reach} options={REACHES.map((o) => ({ ...o, label: tr(o.label) }))} onchange={(reach) => set({ reach })} />
  </SettingRow>
  <Switch label={tr('Slide the other way round')} description={tr('If back and forward feel swapped on your touchpad.')} checked={g.reverse} onchange={(reverse) => set({ reverse })} />
</div>

<h3>{tr('In the library')}</h3>
<div class="card">
  <Switch label={tr('Two fingers sideways go back and forward')} description={tr('Between the screens you have been to.')} checked={g.swipe} onchange={(swipe) => set({ swipe })} />
  <Switch label={tr('Side buttons go back and forward')} description={tr('On mice that have them.')} checked={g.sideButtons} onchange={(sideButtons) => set({ sideButtons })} />
</div>

<h3>{tr('While reading')}</h3>
<div class="card">
  <Switch label={tr('Two fingers sideways turn the page')} description={tr('In books, PDF files and comics shown by pages.')} checked={g.readerSwipe} onchange={(readerSwipe) => set({ readerSwipe })} />
  <Switch label={tr('Scrolling turns the page')} description={tr('The wheel, or two fingers up and down, in books and comics shown by pages.')} checked={g.readerScroll} onchange={(readerScroll) => set({ readerScroll })} />
  <Switch label={tr('Pinch to change the size')} description={tr('The text in books and the page in PDF files. Also with Ctrl and the wheel.')} checked={g.readerZoom} onchange={(readerZoom) => set({ readerZoom })} />
  <SettingRow label={tr('A click at the sides turns the page')} description={tr('How much of each side does it. The rest shows or hides the bars.')}>
    <Select label={tr('A click at the sides turns the page')} value={g.edges} options={EDGES.map((o) => ({ ...o, label: tr(o.label) }))} onchange={(edges) => set({ edges })} />
  </SettingRow>
  <SettingRow label={tr('Side buttons of the mouse')} description={tr('What they do inside a book.')}>
    <Select label={tr('Side buttons of the mouse')} value={g.readerSide} options={SIDES.map((o) => ({ ...o, label: tr(o.label) }))} onchange={(readerSide) => set({ readerSide })} />
  </SettingRow>
</div>

<style>
  .card {
    padding: 4px 20px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
  }

  .card > :global(:is(.row, .setting) + :is(.row, .setting)) {
    border-top: 1px solid var(--border);
  }

  .card > :global(.row) {
    padding: 14px 0;
  }

  h3 {
    margin: 28px 0 10px;
    font-family: var(--serif);
    font-size: 17px;
    font-weight: 600;
  }

  .try {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-height: 170px;
    margin-bottom: 14px;
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--surface-2);
    text-align: center;
    overscroll-behavior: contain;
  }

  .track {
    position: relative;
    width: min(260px, 80%);
    height: 4px;
    border-radius: 2px;
    background: var(--border);
  }

  .track span {
    position: absolute;
    top: 50%;
    left: calc(50% + var(--pull));
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 2px 8px rgb(0 0 0 / 0.25);
    translate: -50% -50%;
  }

  .try p {
    display: flex;
    align-items: center;
    gap: 7px;
    margin: 6px 0 0;
    font-family: var(--serif);
    font-size: 19px;
  }

  .try p.seen {
    color: var(--accent);
    animation: pop 220ms var(--ease);
  }

  @keyframes pop {
    from {
      transform: scale(0.92);
      opacity: 0.4;
    }
  }

  .try small {
    max-width: 46ch;
    color: var(--muted);
    font-size: 12.5px;
  }
</style>
