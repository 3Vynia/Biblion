<script lang="ts">
  import { tr, trn } from '../lib/i18n.svelte'
  import { Tween } from 'svelte/motion'
  import { cubicOut } from 'svelte/easing'
  import { asObject, ui } from '../lib/uiSettings.svelte'

  /** Full effects: specks of light rise in the big card, and a lamp follows the pointer. */
  const full = $derived(ui.value.effects === 'full')
  const DUST = Array.from({ length: 12 }, (_, i) => ({ x: 6 + ((i * 37) % 88), y: 50 + ((i * 23) % 45), s: 2 + (i % 3), d: 7 + (i % 5), at: -i * 0.9 }))
  let lampFrame = 0
  function lamp(e: PointerEvent) {
    if (!full || lampFrame) return
    const el = e.currentTarget as HTMLElement
    const { clientX, clientY } = e
    lampFrame = requestAnimationFrame(() => {
      lampFrame = 0
      const r = el.getBoundingClientRect()
      el.style.setProperty('--lx', `${clientX - r.left}px`)
      el.style.setProperty('--ly', `${clientY - r.top}px`)
    })
  }
  import BookCover from '../components/BookCover.svelte'
  import Icon from '../components/Icon.svelte'
  import ProgressRing from '../components/ProgressRing.svelte'
  import ShelfRow from '../components/ShelfRow.svelte'
  import { api } from '../lib/api'
  import { FORMAT_LABEL, formatBytes, formatCount, isAudio } from '../lib/format'
  import { library } from '../lib/library.svelte'
  import { ms, rise } from '../lib/motion'
  import { oneEntries } from '../lib/bookActions.svelte'
  import { contextMenu } from '../lib/contextMenu.svelte'
  import { allBooks, audiobooks, favorites, formatRoute, nav, readingNow } from '../lib/nav.svelte'
  import type { BookQuery, BookSummary, DayReading } from '../lib/types'
  import { addDays, formatReadingTime, formatShortTime, periodBounds, streaks, weekOf } from '../lib/readingStats'
  import { localDay } from '../lib/readingLog'

  interface Props {
    onselect: (book: BookSummary) => void
    onopen: (book: BookSummary) => void
    onfolders: () => void
  }

  let { onselect, onopen, onfolders }: Props = $props()

  const menuFor = (e: MouseEvent, book: BookSummary) => contextMenu.open(e, book.title, oneEntries(book, { onopen, ondetails: onselect }))

  let reading = $state<BookSummary[]>([])
  let recent = $state<BookSummary[]>([])
  let favs = $state<BookSummary[]>([])
  let toHear = $state<BookSummary[]>([])
  let loaded = $state(false)

  // This week's reading and the streak, for the side of the big card.
  const today = localDay()
  let days = $state<DayReading[]>([])
  $effect(() => {
    void library.revision
    api
      .readingStats(addDays(today, -400), today, 0, 0)
      .then((s) => (days = s.days))
      .catch(() => (days = []))
  })
  const byDay = $derived(new Map(days.map((d) => [d.day, d.seconds])))
  const week = $derived(weekOf(periodBounds('week', today).from).map((day) => ({ day, seconds: byDay.get(day) ?? 0 })))
  const weekTotal = $derived(week.reduce((n, d) => n + d.seconds, 0))
  const weekMax = $derived(Math.max(60 * 20, ...week.map((d) => d.seconds)))
  const streak = $derived(streaks(days.filter((d) => d.seconds > 0).map((d) => d.day), today).current)
  const dayLetter = (day: string) => new Date(day + 'T12:00').toLocaleDateString(undefined, { weekday: 'narrow' })
  const dateLine = new Date().toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' })
  /** Stars for the sky of the big card: fixed, so they never jump. */
  const STARS = Array.from({ length: 34 }, (_, i) => ({ x: (i * 53) % 100, y: (i * 37) % 100, s: i % 7 === 0 ? 2.2 : i % 3 === 0 ? 1.6 : 1, d: 3 + (i % 5), at: -(i % 9) * 0.7 }))

  const list = (q: Omit<BookQuery, 'offset'>) => api.listBooks({ offset: 0, ...q }).then((p) => p.items)

  $effect(() => {
    void library.revision
    Promise.all([
      list({ reading_only: true, sort: 'recently_read', limit: 10 }),
      list({ media: 'books', sort: 'added_desc', limit: 20 }),
      list({ favorites_only: true, sort: 'title', limit: 20 }),
      list({ media: 'audiobooks', sort: 'added_desc', limit: 20 }),
    ])
      .then(([r, a, f, h]) => {
        reading = r
        recent = a
        favs = f
        toHear = h
        loaded = true
      })
      .catch((e) => console.error('home failed to load', e))
  })

  const h = new Date().getHours()
  const greeting = $derived.by(() => {
    return h < 6 ? tr('Good night') : h < 12 ? tr('Good morning') : h < 19 ? tr('Good afternoon') : tr('Good evening')
  })

  // Count-up numbers for the stats tiles.
  const tween = () => new Tween(0, { duration: ms(1100), easing: cubicOut })
  const books = tween()
  const authors = tween()
  const series = tween()
  const finishedCount = tween()
  $effect(() => {
    books.target = library.books
    authors.target = library.stats?.authors ?? 0
    series.target = library.stats?.series ?? 0
    finishedCount.target = library.counts.finished
  })

  const formats = $derived(
    [...(library.stats?.by_format ?? [])].sort((a, b) => b[1] - a[1]).filter(([, n]) => n > 0),
  )
  const maxFormat = $derived(Math.max(1, ...formats.map(([, n]) => n)))
  const hero = $derived(reading[0])
</script>

<div class="home">
  <header class="intro" in:rise={{ y: 8 }}>
    <p class="eyebrow">{greeting} <span class="date">{dateLine}</span></p>
    <h1>
      {#if hero}{tr('Pick up where you left off')}{:else if (library.stats?.books ?? 0) > 0}{tr('What will you read next?')}{:else}{tr('Welcome to Biblion')}{/if}
    </h1>
  </header>

  {#if loaded && (library.stats?.books ?? 0) === 0}
    <div class="welcome" in:rise={{ delay: 80 }}>
      <Icon name="sparkle" size={28} />
      <h2>{tr('Your library is empty')}</h2>
      <p>{tr('Add a folder with your books. Subfolders are included. Audiobook folders are added in Settings.')}</p>
      <button class="primary" onclick={onfolders}>{tr('Add a folder')}</button>
    </div>
  {/if}

  {#if hero}
    <div class="hero" class:full in:rise={{ delay: 60, y: 16 }} onpointermove={lamp} role="presentation">
      <div class="hero-bg" aria-hidden="true">
        <BookCover title={hero.title} coverKey={hero.cover_key} lazy={false} />
      </div>
      <span class="sky" aria-hidden="true">
        {#each STARS as st, i (i)}<i style:left="{st.x}%" style:top="{st.y}%" style:width="{st.s}px" style:height="{st.s}px" style:animation-duration="{st.d}s" style:animation-delay="{st.at}s"></i>{/each}
      </span>
      {#if full}
        <span class="lamp" aria-hidden="true"></span>
        <span class="dust" aria-hidden="true">
          {#each DUST as p, i (i)}<i style:left="{p.x}%" style:top="{p.y}%" style:width="{p.s}px" style:height="{p.s}px" style:animation-duration="{p.d}s" style:animation-delay="{p.at}s"></i>{/each}
        </span>
      {/if}
      <button class="hero-main" onclick={() => onopen(hero)} oncontextmenu={(e) => menuFor(e, hero)}>
      <div class="hero-cover" class:audio-holder={asObject(isAudio(hero.format))}>
        <BookCover title={hero.title} author={hero.authors[0]} coverKey={hero.cover_key} lazy={false} audio={asObject(isAudio(hero.format))} progress={hero.progress} />
      </div>
      <div class="hero-text">
        <span class="label">{isAudio(hero.format) ? tr('Continue listening') : tr('Continue reading')}</span>
        <span class="hero-title">{hero.title}</span>
        <span class="hero-author">{hero.authors.join(', ') || tr('Unknown author')}</span>
        {#if hero.series}
          <span class="hero-series"><Icon name="layers" size={13} /> {hero.series}{#if hero.series_index !== null} · #{hero.series_index}{/if}</span>
        {/if}
        <div class="hero-progress">
          <ProgressRing value={hero.progress ?? 0} size={52} stroke={5} />
          <span class="cta"><Icon name="play" size={14} filled /> {tr('Continue')}</span>
        </div>
      </div>
      </button>
      <button class="week" onclick={() => nav.go({ name: 'stats' })} aria-label={tr('Your reading this week: {time}. See your stats', { time: formatReadingTime(weekTotal) })}>
        <span class="week-head">
          <span class="week-title">{tr('This week')}</span>
          <span class="week-total">{weekTotal ? formatReadingTime(weekTotal) : tr('Nothing yet')}</span>
        </span>
        <span class="bars" aria-hidden="true">
          {#each week as d, i (d.day)}
            <span class="day" class:today={d.day === today} class:future={d.day > today}>
              <span class="col"><span class="level" style:height="{Math.max(d.seconds ? 8 : 0, (d.seconds / weekMax) * 100)}%" style:animation-delay="{200 + i * 60}ms"></span></span>
              <span class="when">{dayLetter(d.day)}</span>
              {#if d.seconds}<span class="tip">{formatShortTime(d.seconds)}</span>{/if}
            </span>
          {/each}
        </span>
        <span class="streak" class:lit={streak > 0}>
          <Icon name="fire" size={15} />
          {streak > 0 ? trn(streak, '{n} day in a row', '{n} days in a row') : tr('Read today to start a streak')}
        </span>
      </button>
    </div>
  {/if}

  {#if reading.length > 1}
    <section class="continue">
      <header>
        <h2>{tr('Also reading')}</h2>
        <button class="ghost all" onclick={() => nav.go(readingNow())}>{tr('See all')}</button>
      </header>
      <div class="cards">
        {#each reading.slice(1, 7) as book, i (book.id)}
          <button class="card" in:rise={{ delay: 120 + i * 50, y: 14 }} onclick={() => onopen(book)} oncontextmenu={(e) => menuFor(e, book)}>
            <div class="mini-cover" class:audio-holder={asObject(isAudio(book.format))}>
              <BookCover title={book.title} author={book.authors[0]} coverKey={book.cover_key} audio={asObject(isAudio(book.format))} progress={book.progress} />
            </div>
            <div class="card-text">
              <span class="title">{book.title}</span>
              <span class="author">{book.authors[0] ?? tr('Unknown author')}</span>
              <div class="bar"><div style:width="{(book.progress ?? 0) * 100}%"></div></div>
              <span class="pct">{isAudio(book.format) ? tr('{percent}% heard', { percent: Math.round((book.progress ?? 0) * 100) }) : tr('{percent}% read', { percent: Math.round((book.progress ?? 0) * 100) })}</span>
            </div>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if recent.length}
    <ShelfRow
      title={tr('Recently added')}
      books={recent}
      {onselect}
      {onopen}
      onall={() => nav.go({ ...allBooks(), title: tr('Recently added'), sort: 'added_desc' })}
    />
  {/if}

  {#if toHear.length}
    <ShelfRow title={tr('Audiobooks')} books={toHear} {onselect} {onopen} onall={() => nav.go(audiobooks())} />
  {/if}

  {#if favs.length}
    <ShelfRow title={tr('Favourites')} books={favs} {onselect} {onopen} onall={() => nav.go(favorites())} />
  {/if}

  {#if library.stats && library.stats.books > 0}
    <section class="stats" in:rise={{ delay: 200 }}>
      <h2>{tr('Your library')}</h2>
      <div class="tiles">
        <div class="tile"><span class="num">{formatCount(Math.round(books.current))}</span><span>{trn(library.books, 'book', 'books')}</span></div>
        {#if library.audiobooks}<div class="tile"><span class="num">{formatCount(library.audiobooks)}</span><span>{trn(library.audiobooks, 'audiobook', 'audiobooks')}</span></div>{/if}
        <div class="tile"><span class="num">{formatCount(Math.round(authors.current))}</span><span>{tr('authors')}</span></div>
        <div class="tile"><span class="num">{formatCount(Math.round(series.current))}</span><span>{tr('series')}</span></div>
        <div class="tile"><span class="num">{formatCount(Math.round(finishedCount.current))}</span><span>{tr('finished')}</span></div>
        <div class="tile wide">
          <span class="num small">{formatBytes(library.stats.total_bytes)}</span><span>{tr('on disk')}</span>
        </div>
      </div>
      <div class="formats">
        {#each formats as [format, n], i (format)}
          <button class="format" onclick={() => nav.go(formatRoute(format, tr(FORMAT_LABEL[format])))}>
            <span class="fname">{tr(FORMAT_LABEL[format])}</span>
            <span class="track"
              ><span class="fill" style:--w="{(n / maxFormat) * 100}%" style:animation-delay="{300 + i * 70}ms"></span></span
            >
            <span class="fcount">{formatCount(n)}</span>
          </button>
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .home {
    height: 100%;
    overflow-y: auto;
    padding: 28px 36px 48px;
  }

  .eyebrow {
    margin: 0 0 4px;
    color: var(--accent);
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  h1 {
    margin: 0;
    font-family: var(--serif);
    font-size: 30px;
    font-weight: 600;
    line-height: 1.2;
  }

  h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 20px;
    font-weight: 600;
  }

  .welcome {
    margin-top: 32px;
    padding: 40px;
    border-radius: 16px;
    text-align: center;
    background: linear-gradient(160deg, var(--accent-soft), transparent 70%), var(--surface);
    border: 1px solid var(--border);
    color: var(--accent);
  }

  .welcome h2 {
    color: var(--text);
    margin: 8px 0 4px;
  }

  .welcome p {
    color: var(--muted);
    margin: 0 0 18px;
  }

  /* Hero "continue reading" card with a blurred cover backdrop. */
  .date {
    margin-left: 8px;
    color: var(--muted);
    font-weight: 500;
  }

  .date::first-letter {
    text-transform: uppercase;
  }

  .hero {
    position: relative;
    isolation: isolate;
    display: flex;
    flex-wrap: wrap;
    align-items: stretch;
    gap: 20px 28px;
    width: 100%;
    margin-top: 22px;
    padding: 24px;
    border: none;
    border-radius: 18px;
    overflow: hidden;
    text-align: left;
    color: #fff;
    background: #2b2118;
    box-shadow: var(--shadow-lift);
    isolation: isolate;
  }

  /* The card is a night sky: dark at the top, warmer at the bottom. */
  .hero::before {
    content: '';
    position: absolute;
    inset: 0;
    z-index: 0;
    background: linear-gradient(180deg, rgb(10 14 30 / 0.55), transparent 55%, rgb(120 60 20 / 0.25));
    pointer-events: none;
  }

  .hero-main,
  .week {
    z-index: 1;
  }

  .hero-main {
    position: relative;
    display: flex;
    flex: 1 1 420px;
    align-items: center;
    gap: 28px;
    min-width: 0;
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    text-align: left;
  }

  .hero-main:hover:not(:disabled) {
    background: none;
  }

  .sky {
    position: absolute;
    inset: 0;
    z-index: 0;
    pointer-events: none;
  }

  .sky i {
    position: absolute;
    border-radius: 50%;
    background: #fff6e0;
    opacity: 0.55;
    animation: twinkle ease-in-out infinite;
  }

  @keyframes twinkle {
    50% {
      opacity: 0.15;
    }
  }

  .hero-series {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
    font-size: 13px;
    opacity: 0.75;
    font-style: italic;
  }

  /* This week, at the side of the card: a column a day, today lit. */
  .week {
    position: relative;
    flex: 0 1 300px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 240px;
    margin-left: auto;
    padding: 16px 18px;
    border-radius: 14px;
    border: 1px solid rgb(255 255 255 / 0.1);
    background: rgb(10 10 14 / 0.32);
    backdrop-filter: blur(10px);
    color: #fff;
    text-align: left;
    transition:
      transform 260ms var(--ease),
      border-color 200ms ease;
  }

  .week:hover:not(:disabled) {
    background: rgb(10 10 14 / 0.42);
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
    transform: translateY(-2px);
  }

  /* When the week goes under the book, it takes the whole width. */
  .hero {
    container-type: inline-size;
  }

  @container (max-width: 800px) {
    .week {
      flex-basis: 100%;
      margin-left: 0;
    }
  }

  .week-head {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }

  .week-title {
    flex: 1;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    opacity: 0.7;
  }

  .week-total {
    font-family: var(--serif);
    font-size: 18px;
    font-weight: 600;
  }

  .bars {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 8px;
    flex: 1;
    min-height: 92px;
  }

  .day {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  .col {
    position: relative;
    flex: 1;
    width: 100%;
    max-width: 22px;
    border-radius: 6px;
    background: rgb(255 255 255 / 0.08);
    overflow: hidden;
  }

  .level {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    border-radius: 6px;
    background: color-mix(in srgb, var(--accent) 70%, transparent);
    transform-origin: bottom;
    animation: rise-up 700ms var(--ease) both;
  }

  @keyframes rise-up {
    from {
      transform: scaleY(0);
    }
  }

  .today .level {
    background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 55%, white), var(--accent));
  }

  .hero.full .today .level {
    box-shadow: 0 0 12px color-mix(in srgb, var(--accent) 80%, transparent);
  }

  .today .col {
    outline: 1px solid color-mix(in srgb, var(--accent) 60%, transparent);
  }

  .future .col {
    background: rgb(255 255 255 / 0.04);
  }

  .when {
    font-size: 11px;
    font-weight: 600;
    opacity: 0.6;
    text-transform: uppercase;
  }

  .today .when {
    opacity: 1;
    color: var(--accent);
  }

  .tip {
    position: absolute;
    bottom: calc(100% + 2px);
    padding: 2px 6px;
    border-radius: 6px;
    background: rgb(0 0 0 / 0.75);
    font-size: 11px;
    white-space: nowrap;
    opacity: 0;
    transform: translateY(4px);
    transition:
      opacity 150ms ease,
      transform 150ms ease;
    pointer-events: none;
  }

  .day:hover .tip {
    opacity: 1;
    transform: none;
  }

  .streak {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 600;
    opacity: 0.75;
  }

  .streak.lit {
    opacity: 1;
    color: color-mix(in srgb, var(--accent) 70%, white);
  }

  .hero-bg {
    position: absolute;
    inset: -40px;
    z-index: -1;
    filter: blur(36px) saturate(1.3) brightness(0.55);
    transform: scale(1.1);
    transition: transform 1.2s var(--ease);
  }

  .hero:hover .hero-bg {
    transform: scale(1.18);
  }

  .hero-cover {
    flex: 0 0 120px;
    height: 180px;
    border-radius: 4px 7px 7px 4px;
    overflow: hidden;
    box-shadow: 0 14px 30px rgb(0 0 0 / 0.45);
    transition: transform 400ms var(--ease);
  }

  .hero-cover.audio-holder {
    flex-basis: calc(168px * var(--audio-ratio));
    height: auto;
  }

  .hero:hover .hero-cover {
    transform: translateY(-4px) rotate(-1.2deg) scale(1.02);
  }

  .hero.full:hover .hero-cover:not(.audio-holder) {
    transform: perspective(800px) translateY(-6px) rotateY(-8deg) rotateX(2deg) scale(1.02);
  }

  .hero-cover,
  .hero-text {
    position: relative;
  }

  /* Warm light under the pointer. */
  .lamp {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background: radial-gradient(420px circle at var(--lx, 30%) var(--ly, 40%), rgb(255 205 130 / 0.16), transparent 70%);
    opacity: 0;
    transition: opacity 500ms ease;
  }

  .hero:hover .lamp {
    opacity: 1;
  }

  .dust {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
  }

  .dust i {
    position: absolute;
    border-radius: 50%;
    background: rgb(255 228 180);
    box-shadow: 0 0 6px rgb(255 228 180 / 0.9);
    opacity: 0;
    animation: dust linear infinite;
  }

  @keyframes dust {
    15% {
      opacity: 0.8;
    }
    to {
      transform: translate(40px, -150px);
      opacity: 0;
    }
  }

  .hero.full .cta {
    box-shadow: 0 6px 20px color-mix(in srgb, var(--accent) 45%, transparent), inset 0 1px 0 rgb(255 255 255 / 0.35);
  }

  .hero-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .label {
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    opacity: 0.75;
  }

  .hero-title {
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
    line-height: 1.2;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .hero-author {
    opacity: 0.8;
  }

  .hero-progress {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-top: 14px;
    --text: #fff;
  }

  .cta {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
    border-radius: 20px;
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
    transition: transform 200ms var(--ease);
  }

  .hero:hover .cta {
    transform: translateX(4px);
  }

  /* Other books in progress. */
  .continue {
    margin-top: 28px;
  }

  .continue header {
    display: flex;
    align-items: center;
    margin-bottom: 10px;
  }

  .continue h2 {
    flex: 1;
  }

  .all {
    color: var(--accent);
    font-weight: 600;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 12px;
  }

  .card {
    display: flex;
    gap: 14px;
    padding: 12px;
    border-radius: 12px;
    text-align: left;
    background: var(--surface);
    border: 1px solid var(--border);
    transition:
      transform 220ms var(--ease),
      box-shadow 220ms var(--ease),
      background 140ms ease;
  }

  .card:hover:not(:disabled) {
    background: var(--surface);
    transform: translateY(-3px);
    box-shadow: var(--shadow);
  }

  .mini-cover {
    flex: 0 0 56px;
    height: 84px;
    border-radius: 3px 5px 5px 3px;
    overflow: hidden;
    box-shadow: var(--shadow);
  }

  .mini-cover.audio-holder {
    flex-basis: calc(74px * var(--audio-ratio));
    align-items: center;
  }

  .card-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }

  .title,
  .author {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .title {
    font-weight: 600;
  }

  .author,
  .pct {
    font-size: 12px;
    color: var(--muted);
  }

  .bar {
    height: 4px;
    margin-top: auto;
    border-radius: 2px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .bar div {
    height: 100%;
    background: var(--accent);
    border-radius: 2px;
  }

  /* Full effects: the cards glow warm when touched, the progress shines. */
  :global(html[data-effects='full']) .card:hover:not(:disabled) {
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
    box-shadow:
      var(--shadow-lift),
      0 0 0 1px color-mix(in srgb, var(--accent) 20%, transparent);
  }

  :global(html[data-effects='full']) .card:hover .mini-cover:not(.audio-holder) {
    transform: perspective(500px) rotateY(-8deg);
  }

  .mini-cover {
    transition: transform 300ms var(--ease);
  }

  :global(html[data-effects='full']) .bar div {
    background: linear-gradient(90deg, var(--accent), color-mix(in srgb, var(--accent) 60%, white));
    box-shadow: 0 0 8px color-mix(in srgb, var(--accent) 70%, transparent);
  }

  /* Stats. */
  .stats {
    margin-top: 34px;
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 12px;
    margin-top: 12px;
  }

  .tile {
    display: flex;
    flex-direction: column;
    padding: 16px;
    border-radius: 12px;
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--muted);
  }

  .num {
    font-family: var(--serif);
    font-size: 28px;
    font-weight: 600;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .num.small {
    font-size: 22px;
  }

  .formats {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 16px;
    max-width: 560px;
  }

  .format {
    display: grid;
    grid-template-columns: 56px 1fr 70px;
    align-items: center;
    gap: 12px;
    padding: 6px 8px;
    border: none;
    background: transparent;
    border-radius: 8px;
  }

  .fname {
    font-weight: 600;
    font-size: 12px;
    text-align: left;
  }

  .track {
    height: 8px;
    border-radius: 4px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .fill {
    display: block;
    height: 100%;
    width: var(--w);
    border-radius: 4px;
    background: linear-gradient(90deg, var(--accent), color-mix(in srgb, var(--accent) 60%, #e6c27a));
    transform-origin: left;
    animation: grow 900ms var(--ease) both;
  }

  @keyframes grow {
    from {
      transform: scaleX(0);
    }
  }

  .fcount {
    text-align: right;
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
</style>
