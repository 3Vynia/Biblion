<script lang="ts">
  // The audiobook screen. Playback lives in lib/listen/player, so closing
  // this only hides it: the book keeps playing in the small player.
  import { tr } from '../lib/i18n.svelte'
  import { onMount } from 'svelte'
  import BookCover from '../components/BookCover.svelte'
  import Cassette from '../components/Cassette.svelte'
  import Icon from '../components/Icon.svelte'
  import { api, errorMessage } from '../lib/api'
  import { confirm, dialog } from '../lib/dialog.svelte'
  import { library } from '../lib/library.svelte'
  import { BACK_SECONDS, FORWARD_SECONDS, MAX_SPEED, MIN_SPEED, player, SPEEDS } from '../lib/listen/player.svelte'
  import { clock, placeFromLocator, timeLeft, type Chapter } from '../lib/listen/timeline'
  import { rise } from '../lib/motion'
  import { rangeFill } from '../lib/rangeFill'
  import { handleGlobalKey, plain, typing } from '../lib/shortcuts.svelte'
  import type { Annotation, Book } from '../lib/types'
  import { ACCENTS, ui } from '../lib/uiSettings.svelte'

  interface Props {
    book: Book
    startAt?: string
    onclose: () => void
  }

  let { book, startAt, onclose }: Props = $props()

  const SLEEP_MINUTES = [10, 15, 30, 45, 60]
  /** With more chapters than this, the gaps between them would eat the bar. */
  const MAX_GAPS = 60

  let panel = $state<'speed' | 'sleep' | null>(null)
  let tab = $state<'chapters' | 'bookmarks'>('chapters')
  let bookmarks = $state<Annotation[]>([])
  let marked = $state(false)
  let notice = $state<string | null>(null)
  let dragging = $state<number | null>(null)
  let list = $state<HTMLElement>()
  let root: HTMLDivElement

  const t = $derived(player.timeline)
  const chapter = $derived(player.chapter)
  const inChapter = $derived(dragging ?? (chapter ? player.position - chapter.start : 0))
  const left = $derived(t ? (t.seconds - player.position) / player.speed : 0)
  const sleepLabel = $derived(
    !player.sleep ? tr('Sleep timer') : 'left' in player.sleep ? clock(player.sleep.left) : tr('End of chapter'),
  )
  const speedLabel = (v: number) => `${Number(v.toFixed(2))}×`

  const loadBookmarks = async () => {
    bookmarks = (await api.bookAnnotations(book.id)).filter((a) => a.kind === 'bookmark')
  }

  onMount(() => {
    root.focus() // or the keys would still reach the library behind
    void player.open(book, startAt)
    loadBookmarks().catch((e) => console.error('bookmarks failed to load', e))
  })

  // Keep the chapter being played in sight.
  $effect(() => {
    const i = chapter?.index
    if (i === undefined || tab !== 'chapters') return
    list?.querySelector(`[data-chapter="${i}"]`)?.scrollIntoView({ block: 'nearest' })
  })

  async function addBookmark() {
    if (!t || !chapter) return
    try {
      await api.addAnnotation({
        book_id: book.id,
        kind: 'bookmark',
        locator: player.locator(),
        // Kept in English: the list shows only the time.
        text: 'At ' + clock(player.position),
        note: null,
        color: null,
        chapter: chapter.title,
        percent: player.position / t.seconds,
      })
      marked = true
      setTimeout(() => (marked = false), 1400)
      await loadBookmarks()
      library.refresh()
    } catch (e) {
      notice = errorMessage(e)
    }
  }

  async function removeBookmark(a: Annotation) {
    const ok = await confirm({
      title: tr('Remove this bookmark?'),
      message: `${a.chapter ?? player.title} · ${a.text.replace(/^At /, '')}`,
      confirmLabel: tr('Remove bookmark'),
      danger: true,
    })
    if (!ok) return
    try {
      await api.deleteAnnotation(a.id)
      bookmarks = bookmarks.filter((b) => b.id !== a.id)
      library.refresh()
    } catch (e) {
      notice = errorMessage(e)
    }
  }

  function goToBookmark(a: Annotation) {
    const place = placeFromLocator(a.locator)
    if (place && t) player.seek(t.position(place))
  }

  function playChapter(c: Chapter) {
    player.seek(c.start)
    player.play()
  }

  function drop() {
    if (dragging !== null && chapter) player.seek(chapter.start + dragging)
    dragging = null
  }

  function seekInBook(e: MouseEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect()
    if (t) player.seek(((e.clientX - box.left) / box.width) * t.seconds)
  }

  /** In a low window the choices may open below the edge. */
  function reveal(node: HTMLElement) {
    setTimeout(() => node.scrollIntoView({ block: 'nearest', behavior: ui.value.animations ? 'smooth' : 'auto' }), 330)
  }

  function stop() {
    player.close()
    onclose()
  }

  const KEYS: Record<string, () => void> = {
    ' ': () => player.toggle(),
    k: () => player.toggle(),
    ArrowLeft: () => player.skip(-BACK_SECONDS),
    ArrowRight: () => player.skip(FORWARD_SECONDS),
    '[': () => player.previousChapter(),
    ']': () => player.nextChapter(),
    b: addBookmark,
    '-': () => player.setSpeed(player.speed - 0.05),
    '+': () => player.setSpeed(player.speed + 0.05),
    '=': () => player.setSpeed(player.speed + 0.05),
  }

  /** The mouse does not move the focus, so Space always means play or pause. */
  function keepFocus(e: MouseEvent) {
    if ((e.target as HTMLElement).closest('button')) e.preventDefault()
  }

  function onKey(e: KeyboardEvent) {
    if (dialog.current || handleGlobalKey(e)) return
    if (e.key === 'Escape') {
      e.preventDefault()
      if (panel) panel = null
      else onclose()
      return
    }
    // A focused slider keeps its arrows; a focused button, its space bar.
    const el = e.target as HTMLElement | null
    if (!plain(e) || typing(e) || (e.key === ' ' && el?.closest?.('button'))) return
    const run = KEYS[e.key.length === 1 ? e.key.toLowerCase() : e.key]
    if (!run) return
    e.preventDefault()
    run()
  }
</script>

<svelte:window onkeydown={onKey} />

<div
  bind:this={root}
  class="listen"
  class:playing={player.playing}
  style:--accent={ACCENTS[ui.value.accent].dark}
  role="dialog"
  aria-modal="true"
  tabindex="-1"
  onmousedown={keepFocus}
  aria-label={tr('Listening to {title}', { title: player.title })}
  in:rise={{ y: 0, scale: 0.985, duration: 320 }}
>
  <div class="backdrop" aria-hidden="true"><BookCover title={player.title} coverKey={book.cover_key} lazy={false} bare /></div>

  <header>
    <button class="icon" onclick={onclose} title={tr('Back to the library (Esc)')} aria-label={tr('Back to the library')}><Icon name="chevronLeft" size={20} /></button>
    <span class="spacer"></span>
    <button class="text" onclick={stop} title={tr('Save the place and stop')}>{tr('Stop listening')}</button>
  </header>

  {#if player.status === 'error'}
    <div class="message" role="alert">
      <h2>{tr('This audiobook cannot be played')}</h2>
      <p>{player.error}</p>
      <div>
        <button onclick={() => player.open(book, startAt)}>{tr('Try again')}</button>
        <button onclick={stop}>{tr('Back to the library')}</button>
      </div>
    </div>
  {:else}
    <div class="stage">
      <section class="deck" class:open={panel !== null}>
        <div class="art">
          <div class="halo" aria-hidden="true"></div>
          {#if book.cover_key}<div class="sleeve"><BookCover title={player.title} coverKey={book.cover_key} lazy={false} /></div>{/if}
          <div class="tape" class:alone={!book.cover_key}>
            <Cassette title={player.title} author={book.metadata.authors[0]} progress={t ? player.position / t.seconds : 0} playing={player.playing} />
          </div>
        </div>

        <div class="now">
          <h1>{chapter?.title ?? player.title}</h1>
          <p>{player.title}{book.metadata.authors.length ? ` · ${book.metadata.authors.join(', ')}` : ''}</p>
        </div>

        <div class="scrub">
          <input
            type="range"
            min="0"
            max={chapter?.seconds ?? 1}
            step="1"
            value={inChapter}
            disabled={!chapter}
            use:rangeFill={[inChapter, chapter?.seconds]}
            oninput={(e) => (dragging = Number(e.currentTarget.value))}
            onchange={drop}
            aria-label={tr('Place in the chapter')}
            aria-valuetext="{clock(inChapter)} of {clock(chapter?.seconds ?? 0)}"
          />
          <div class="times"><span>{clock(inChapter)}</span><span>−{clock((chapter?.seconds ?? 0) - inChapter)}</span></div>
        </div>

        <div class="controls">
          <button class="icon" onclick={() => player.previousChapter()} title={tr('Previous chapter ([)')} aria-label={tr('Previous chapter')}><Icon name="skip-back" size={22} filled /></button>
          <button class="icon jump" onclick={() => player.skip(-BACK_SECONDS)} title={tr('Back {n} seconds (←)', { n: BACK_SECONDS })} aria-label={tr('Back {n} seconds', { n: BACK_SECONDS })}
            ><Icon name="rewind" size={38} strokeWidth={1.4} /><span>{BACK_SECONDS}</span></button
          >
          <button class="play" onclick={() => player.toggle()} disabled={player.status !== 'ready'} title={player.playing ? tr('Pause (Space)') : tr('Play (Space)')} aria-label={player.playing ? tr('Pause') : tr('Play')}
            ><Icon name={player.playing ? 'pause' : 'play'} size={34} filled /></button
          >
          <button class="icon jump" onclick={() => player.skip(FORWARD_SECONDS)} title={tr('Forward {n} seconds (→)', { n: FORWARD_SECONDS })} aria-label={tr('Forward {n} seconds', { n: FORWARD_SECONDS })}
            ><Icon name="forward" size={38} strokeWidth={1.4} /><span>{FORWARD_SECONDS}</span></button
          >
          <button class="icon" onclick={() => player.nextChapter()} title={tr('Next chapter (])')} aria-label={tr('Next chapter')}><Icon name="skip-forward" size={22} filled /></button>
        </div>

        {#if t}
          <div class="whole">
            <!-- The chapter list does the same from the keyboard. -->
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <div class="chapters-bar" class:gaps={t.chapters.length <= MAX_GAPS} role="presentation" onclick={seekInBook}>
              {#each t.chapters as c (c.index)}
                <span
                  title="{c.title} · {clock(c.start)}"
                  class:now={c.index === chapter?.index}
                  style:flex-grow={c.seconds}
                  style:--done="{Math.min(1, Math.max(0, (player.position - c.start) / (c.seconds || 1))) * 100}%"
                ></span>
              {/each}
            </div>
            <div class="times">
              <span>{tr('{position}% of the book', { position: Math.floor((player.position / t.seconds) * 100) })}</span>
              <span>{player.speed === 1 ? tr('{time} left', { time: timeLeft(left) }) : tr('{time} left at {speed}', { time: timeLeft(left), speed: speedLabel(player.speed) })}</span>
            </div>
          </div>
        {/if}

        <div class="tools">
          <button class:on={panel === 'speed'} onclick={() => (panel = panel === 'speed' ? null : 'speed')} aria-expanded={panel === 'speed'} aria-label={tr('Speed, {speed}', { speed: speedLabel(player.speed) })}
            ><strong>{speedLabel(player.speed)}</strong> {tr('Speed')}</button
          >
          <button class:on={panel === 'sleep' || player.sleep !== null} onclick={() => (panel = panel === 'sleep' ? null : 'sleep')} aria-expanded={panel === 'sleep'}
            ><Icon name="moon" size={16} /> {sleepLabel}</button
          >
          <button onclick={addBookmark} disabled={!t} title={tr('Bookmark this moment (B)')}
            ><Icon name={marked ? 'check' : 'bookmark'} size={16} /> {marked ? tr('Saved') : tr('Bookmark')}</button
          >
        </div>

        {#if panel === 'speed'}
          <div class="panel" use:reveal in:rise={{ y: -6, duration: 180 }}>
            <div class="choices" role="radiogroup" aria-label={tr('Speed')}>
              {#each SPEEDS as s (s)}
                <button role="radio" aria-checked={player.speed === s} class:on={player.speed === s} onclick={() => player.setSpeed(s)}>{speedLabel(s)}</button>
              {/each}
            </div>
            <input
              type="range"
              min={MIN_SPEED}
              max={MAX_SPEED}
              step="0.05"
              value={player.speed}
              use:rangeFill={player.speed}
              oninput={(e) => player.setSpeed(Number(e.currentTarget.value))}
              aria-label={tr('Exact speed')}
              aria-valuetext={speedLabel(player.speed)}
            />
          </div>
        {:else if panel === 'sleep'}
          <div class="panel" use:reveal in:rise={{ y: -6, duration: 180 }}>
            <div class="choices">
              {#each SLEEP_MINUTES as m (m)}
                <button onclick={() => (player.sleepIn(m), (panel = null))}>{tr('{m} min', { m })}</button>
              {/each}
              <button onclick={() => (player.sleepAtChapterEnd(), (panel = null))}>{tr('End of chapter')}</button>
              {#if player.sleep}<button class="off" onclick={() => (player.cancelSleep(), (panel = null))}>{tr('Turn off')}</button>{/if}
            </div>
          </div>
        {/if}
        {#if notice}<p class="notice" role="alert">{notice}</p>{/if}
      </section>

      <aside>
        <div class="tabs" role="tablist">
          <button role="tab" aria-selected={tab === 'chapters'} class:on={tab === 'chapters'} onclick={() => (tab = 'chapters')}>{tr('Chapters')} <small>{t?.chapters.length ?? ''}</small></button>
          <button role="tab" aria-selected={tab === 'bookmarks'} class:on={tab === 'bookmarks'} onclick={() => (tab = 'bookmarks')}>{tr('Bookmarks')} <small>{bookmarks.length || ''}</small></button>
        </div>
        <div class="list" bind:this={list}>
          {#if tab === 'chapters'}
            {#each t?.chapters ?? [] as c (c.index)}
              {@const on = c.index === chapter?.index}
              <button class="row" class:on class:heard={c.start + c.seconds <= player.position} data-chapter={c.index} aria-current={on} onclick={() => playChapter(c)} disabled={c.seconds === 0}>
                <span class="n">
                  {#if on}<span class="bars" aria-hidden="true"><i></i><i></i><i></i></span>{:else}{c.index + 1}{/if}
                </span>
                <span class="name">{c.title}</span>
                <span class="len">{c.seconds ? clock(c.seconds) : tr('Unreadable')}</span>
              </button>
            {/each}
          {:else}
            {#each bookmarks as a (a.id)}
              <div class="mark">
                <button class="row" onclick={() => goToBookmark(a)}>
                  <span class="n"><Icon name="bookmark" size={15} filled /></span>
                  <span class="name">{a.chapter ?? player.title}</span>
                  <span class="len">{a.text.replace(/^At /, '')}</span>
                </button>
                <button class="icon" onclick={() => removeBookmark(a)} title={tr('Remove bookmark')} aria-label={tr('Remove bookmark at {text}', { text: a.text.replace(/^At /, '') })}><Icon name="trash" size={15} /></button>
              </div>
            {:else}
              <p class="empty">{tr('Press B to keep a moment of this book.')}</p>
            {/each}
          {/if}
        </div>
      </aside>
    </div>
  {/if}
</div>

<style>
  /* Always dark: the colour comes from the cover behind it. */
  .listen {
    --text: #f4efe6;
    --muted: rgb(244 239 230 / 0.64);
    --line: rgb(255 255 255 / 0.14);
    --r-border: rgb(255 255 255 / 0.2);
    position: fixed;
    inset: 0;
    z-index: 40;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: #121214;
    color: var(--text);
    color-scheme: dark;
    isolation: isolate;
    outline: none;
  }

  .backdrop {
    position: absolute;
    inset: -80px;
    z-index: -1;
    filter: blur(60px) saturate(1.5) brightness(0.42);
    transform: scale(1.15);
  }

  button {
    border-color: transparent;
    background: transparent;
    color: inherit;
  }

  button:hover:not(:disabled) {
    background: rgb(255 255 255 / 0.1);
  }

  :is(button, input):focus-visible {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }

  header {
    display: flex;
    align-items: center;
    padding: 12px 16px;
  }

  .spacer {
    flex: 1;
  }

  .text {
    color: var(--muted);
    font-size: 13px;
  }

  .icon {
    display: grid;
    place-items: center;
    padding: 8px;
    border-radius: 50%;
  }

  .stage {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(300px, 400px);
    gap: 24px;
    padding: 0 32px 28px;
  }

  .deck {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: clamp(12px, 2.2vh, 22px);
    min-height: 0;
    overflow-y: auto;
    padding: 12px;
  }

  .deck > * {
    width: min(540px, 100%);
    flex-shrink: 0;
  }

  /* Centred when it fits; scrolled from the top, not cut, when it does not. */
  .deck > :first-child {
    margin-top: auto;
  }

  .deck > :last-child {
    margin-bottom: auto;
  }

  .art {
    position: relative;
    isolation: isolate;
    display: grid;
    place-items: center;
    height: clamp(120px, 40vh, 420px);
    transition: height 320ms var(--ease);
  }

  /* Room for the speed or sleep choices. */
  .open .art {
    height: clamp(90px, 26vh, 420px);
  }

  .sleeve {
    height: 100%;
    aspect-ratio: 5 / 7;
    border-radius: 10px;
    overflow: hidden;
    box-shadow: 0 24px 60px rgb(0 0 0 / 0.55);
    transition: transform 700ms var(--ease);
    transform: scale(0.95);
  }

  .playing .sleeve {
    transform: none;
  }

  /* The cassette, half out of its cover. */
  .tape {
    position: absolute;
    bottom: -2%;
    height: 56%;
    aspect-ratio: 200 / 128;
  }

  .tape.alone {
    bottom: 5%;
    height: 90%;
  }

  /* A light behind the cover that breathes while the book is being told. */
  .halo {
    position: absolute;
    z-index: -1;
    width: 78%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: radial-gradient(closest-side, color-mix(in srgb, var(--accent) 60%, transparent), transparent);
    opacity: 0.15;
    transition: opacity 900ms ease;
  }

  .playing .halo {
    opacity: 0.7;
    animation: breathe 5s ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      transform: scale(1.14);
    }
  }

  .now {
    position: relative; /* above the shadow of the cover */
    text-align: center;
  }

  h1 {
    margin: 0 0 4px;
    font-family: var(--serif);
    font-size: clamp(20px, 3.2vh, 30px);
    line-height: 1.2;
    font-weight: 600;
    text-wrap: balance;
    overflow-wrap: anywhere;
  }

  .now p {
    margin: 0;
    color: var(--muted);
  }

  .scrub input,
  .panel input {
    width: 100%;
    margin: 0;
  }

  .times {
    display: flex;
    justify-content: space-between;
    margin-top: 6px;
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 14px;
  }

  .jump {
    position: relative;
  }

  .jump span {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding-top: 2px;
    font-size: 11px;
    font-weight: 700;
  }

  .play {
    display: grid;
    place-items: center;
    width: 76px;
    height: 76px;
    padding: 0;
    border-radius: 50%;
    background: var(--text);
    color: #17181a;
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.35);
  }

  .play:hover:not(:disabled) {
    background: #fff;
  }

  .chapters-bar {
    display: flex;
    align-items: center;
    height: 18px;
    cursor: pointer;
  }

  .chapters-bar.gaps {
    gap: 3px;
  }

  .chapters-bar span {
    flex-basis: 0;
    min-width: 0;
    height: 5px;
    background: linear-gradient(to right, var(--accent) var(--done), var(--line) var(--done));
    transition: height 160ms ease;
  }

  .chapters-bar.gaps span {
    border-radius: 3px;
  }

  .chapters-bar span:hover,
  .chapters-bar span.now {
    height: 10px;
  }

  .tools,
  .choices {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
  }

  .tools button,
  .choices button,
  .message button {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 7px 14px;
    border-radius: 999px;
    border-color: var(--line);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .tools .on,
  .choices .on {
    background: var(--text);
    color: #17181a;
  }

  .panel {
    display: grid;
    gap: 14px;
    padding: 14px;
    border-radius: 14px;
    background: rgb(0 0 0 / 0.28);
  }

  .off {
    color: var(--muted);
  }

  .notice {
    margin: 0;
    text-align: center;
    color: #ffb4a6;
  }

  aside {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-radius: 18px;
    background: rgb(0 0 0 / 0.28);
    overflow: hidden;
  }

  .tabs {
    display: flex;
    gap: 4px;
    padding: 12px 12px 8px;
  }

  .tabs button {
    color: var(--muted);
    font-weight: 600;
  }

  .tabs button.on {
    color: var(--text);
    background: rgb(255 255 255 / 0.1);
  }

  .tabs small {
    font-weight: 400;
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 8px 12px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 10px;
    border-radius: 10px;
    text-align: left;
  }

  .row.on {
    background: rgb(255 255 255 / 0.12);
  }

  .row.heard {
    color: var(--muted);
  }

  .n {
    flex: 0 0 26px;
    display: grid;
    place-items: center;
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .len {
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .mark {
    display: flex;
    align-items: center;
  }

  .empty {
    padding: 24px 12px;
    text-align: center;
    color: var(--muted);
  }

  .bars {
    display: flex;
    align-items: end;
    gap: 2px;
    height: 14px;
  }

  .bars i {
    width: 3px;
    height: 30%;
    border-radius: 1px;
    background: var(--accent);
  }

  .playing .bars i {
    height: 100%;
    transform-origin: bottom;
    animation: bounce 900ms ease-in-out infinite alternate;
  }

  .bars i:nth-child(2) {
    animation-delay: -500ms;
  }

  .bars i:nth-child(3) {
    animation-delay: -250ms;
  }

  @keyframes bounce {
    from {
      transform: scaleY(0.25);
    }
  }

  .message {
    margin: auto;
    max-width: 460px;
    padding: 24px;
    text-align: center;
  }

  .message p {
    color: var(--muted);
    line-height: 1.5;
  }

  .message div {
    display: flex;
    justify-content: center;
    gap: 8px;
  }

  @media (max-width: 860px) {
    .stage {
      display: block;
      overflow-y: auto;
      padding: 0 16px 20px;
    }

    .deck {
      overflow: visible;
    }

    aside {
      margin-top: 20px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .playing .halo,
    .playing .bars i {
      animation: none;
    }
  }
</style>
