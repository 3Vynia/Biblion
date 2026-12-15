<script lang="ts">
  // Reading statistics for a week, a month or a year: time read, today and
  // its streak, goals, a calendar of reading days, finished and most-read
  // books. Reading time can be put right from here.
  import { i18n, msg, tr, trn } from '../lib/i18n.svelte'
  import { Tween } from 'svelte/motion'
  import { cubicOut } from 'svelte/easing'
  import BookCover from '../components/BookCover.svelte'
  import Icon from '../components/Icon.svelte'
  import ReadingLog from '../components/ReadingLog.svelte'
  import { api, errorMessage } from '../lib/api'
  import { prompt } from '../lib/dialog.svelte'
  import { formatCount, formatDate } from '../lib/format'
  import { library } from '../lib/library.svelte'
  import { ms, rise } from '../lib/motion'
  import { localDay } from '../lib/readingLog'
  import {
    LEVELS,
    addDays,
    byMonth,
    dayToDate,
    formatReadingTime,
    formatShortTime,
    level,
    monthGrid,
    niceMax,
    periodBounds,
    shiftPeriod,
    streaks,
    weekOf,
    type Period,
  } from '../lib/readingStats'
  import type { BookSummary, DayReading, ReadingStats } from '../lib/types'
  import { ui } from '../lib/uiSettings.svelte'

  interface Props {
    onopen: (book: BookSummary) => void
  }
  let { onopen }: Props = $props()

  const today = localDay()
  const thisYear = Number(today.slice(0, 4))
  const MONTHS = $derived(Array.from({ length: 12 }, (_, m) => new Date(2024, m, 1).toLocaleDateString(i18n.locale, { month: 'short' })))
  const MONTHS_LONG = $derived(Array.from({ length: 12 }, (_, m) => new Date(2024, m, 1).toLocaleDateString(i18n.locale, { month: 'long' })))
  // Monday first: 1 January 2024 was one.
  const WEEKDAYS = $derived(Array.from({ length: 7 }, (_, d) => new Date(2024, 0, d + 1).toLocaleDateString(i18n.locale, { weekday: 'short' })))
  const WEEKDAY_LETTERS = $derived(Array.from({ length: 7 }, (_, d) => new Date(2024, 0, d + 1).toLocaleDateString(i18n.locale, { weekday: 'narrow' })))

  let period = $state<Period>('month')
  /** Any day of the period shown. */
  let anchor = $state(today)
  let stats = $state<ReadingStats | null>(null)
  /** The last year and a bit up to today: for today, the streak and the goals. */
  let recent = $state<ReadingStats | null>(null)
  let error = $state<string | null>(null)
  let showTable = $state(false)
  let correcting = $state(false)

  const bounds = $derived(periodBounds(period, anchor))
  const isNow = $derived(bounds.from <= today && today <= bounds.to)
  const year = $derived(Number(anchor.slice(0, 4)))

  async function load() {
    const b = bounds
    try {
      const s = await api.readingStats(b.from, b.to, b.start, b.end)
      if (b === bounds) stats = s
      error = null
    } catch (e) {
      error = errorMessage(e)
    }
  }

  async function loadRecent() {
    const y = periodBounds('year', today)
    try {
      recent = await api.readingStats(addDays(today, -400), today, y.start, y.end)
    } catch (e) {
      error = errorMessage(e)
    }
  }

  $effect(() => {
    void library.revision
    void bounds
    load()
  })

  $effect(() => {
    void library.revision
    loadRecent()
  })

  const byDay = $derived(new Map((stats?.days ?? []).map((d) => [d.day, d])))
  const recentByDay = $derived(new Map((recent?.days ?? []).map((d) => [d.day, d])))
  const total = $derived(stats?.days.reduce((n, d) => n + d.seconds, 0) ?? 0)
  const pages = $derived(stats?.days.reduce((n, d) => n + d.pages, 0) ?? 0)
  const readingDays = $derived(stats?.days.filter((d) => d.seconds > 0).length ?? 0)
  const streak = $derived(
    streaks(
      (recent?.days ?? []).filter((d) => d.seconds > 0).map((d) => d.day),
      today,
    ),
  )
  const todaySeconds = $derived(recentByDay.get(today)?.seconds ?? 0)
  const thisWeek = $derived(weekOf(periodBounds('week', today).from))
  const weekPages = $derived(thisWeek.reduce((n, d) => n + (recentByDay.get(d)?.pages ?? 0), 0))

  const goals = $derived({ books: ui.value.readingGoal, minutes: ui.value.dailyGoal, pages: ui.value.weeklyPages })
  const finishedThisYear = $derived(recent?.finished.length ?? 0)
  const metDays = $derived(thisWeek.filter((d) => goals.minutes > 0 && (recentByDay.get(d)?.seconds ?? 0) >= goals.minutes * 60).length)
  // Where the year should be by now, to say whether the goal is on track.
  const yearElapsed = $derived.by(() => {
    const b = periodBounds('year', today)
    return Math.min(1, (Date.now() / 1000 - b.start) / (b.end - b.start))
  })
  const onTrack = $derived(goals.books > 0 && finishedThisYear >= Math.floor(goals.books * yearElapsed))

  const hero = new Tween(0, { duration: ms(900), easing: cubicOut })
  const ring = new Tween(0, { duration: ms(900), easing: cubicOut })
  $effect(() => {
    hero.target = total
    ring.target = goals.minutes ? Math.min(1, todaySeconds / (goals.minutes * 60)) : todaySeconds > 0 ? 1 : 0
  })

  const topBookMax = $derived(Math.max(1, ...(stats?.top_books.map((b) => b.seconds) ?? [1])))
  const topAuthorMax = $derived(Math.max(1, ...(stats?.top_authors.map((a) => a.seconds) ?? [1])))
  const months = $derived(byMonth(stats?.days ?? []))
  const monthMax = $derived(niceMax(Math.max(...months.map((m) => m.seconds))))
  const busiest = $derived(months.reduce((a, b) => (b.seconds > a.seconds ? b : a), months[0]))
  const week = $derived(period === 'week' ? weekOf(bounds.from) : [])
  const weekMax = $derived(Math.max(goals.minutes * 60, 30 * 60, ...week.map((d) => byDay.get(d)?.seconds ?? 0)))

  /** The period in words: "14 – 20 Dec 2026", "December 2026", "2026". */
  const periodName = $derived.by(() => {
    if (period === 'year') return String(year)
    const first = dayToDate(bounds.from)
    if (period === 'month') return first.toLocaleDateString(i18n.locale, { month: 'long', year: 'numeric' })
    const last = dayToDate(bounds.to)
    const short = { day: 'numeric', month: 'short' } as const
    return `${first.toLocaleDateString(i18n.locale, short)} – ${last.toLocaleDateString(i18n.locale, { ...short, year: 'numeric' })}`
  })

  const PERIODS = [
    ['week', msg('Week')],
    ['month', msg('Month')],
    ['year', msg('Year')],
  ] as const

  function pickPeriod(p: Period) {
    // Keep the place: today when it is in view, else the first day shown.
    if (!isNow) anchor = bounds.from
    period = p
  }

  const step = (n: number) => (anchor = shiftPeriod(period, anchor, n))
  const canGoOn = $derived(bounds.to < today)

  function openMonth(m: number) {
    anchor = `${year}-${String(m + 1).padStart(2, '0')}-01`
    period = 'month'
  }

  // One tooltip for the calendars and the month chart.
  let tip = $state<{ x: number; y: number; value: string; label: string } | null>(null)
  function showTip(e: PointerEvent | FocusEvent, value: string, label: string) {
    const r = (e.currentTarget as Element).getBoundingClientRect()
    tip = { x: r.left + r.width / 2, y: r.top, value, label }
  }
  const hideTip = () => (tip = null)
  const longDate = (day: string) => dayToDate(day).toLocaleDateString(i18n.locale, { weekday: 'long', month: 'long', day: 'numeric' })
  const dayTip = (e: PointerEvent | FocusEvent, day: string, d: DayReading | undefined) =>
    showTip(e, d?.seconds ? formatReadingTime(d.seconds) : tr('No reading'), `${longDate(day)}${d?.pages ? `, ${trn(d.pages, '{n} page', '{n} pages')}` : ''}`)

  async function editGoal(kind: 'books' | 'minutes' | 'pages') {
    const text = {
      books: { title: tr('Books to finish this year'), label: tr('Books to finish in {year}', { year: thisYear }), max: 1000, key: 'readingGoal' },
      minutes: { title: tr('Minutes to read each day'), label: tr('Minutes a day'), max: 600, key: 'dailyGoal' },
      pages: { title: tr('Pages to read each week'), label: tr('Pages a week'), max: 10_000, key: 'weeklyPages' },
    }[kind]
    const value = await prompt({
      title: text.title,
      label: text.label,
      value: goals[kind] ? String(goals[kind]) : '',
      confirmLabel: tr('Save goal'),
      maxLength: 5,
    })
    if (value === null) return
    const n = Math.round(Number(value || 0))
    if (Number.isFinite(n) && n >= 0) ui.update({ [text.key]: Math.min(text.max, n) })
  }

  // Chart geometry, in pixels of the measured width.
  const CHART_H = 150
  const AXIS_W = 40
  let chartWidth = $state(640)
  const SLOT = $derived((chartWidth - AXIS_W) / 12)
  const COL_W = $derived(Math.min(24, SLOT * 0.55))
  const RING = 2 * Math.PI * 52
</script>

<div class="screen">
  <header>
    <div class="titles">
      <h1>{tr('Reading stats')}</h1>
      <span class="period-name" aria-live="polite">{periodName}</span>
    </div>
    <div class="controls">
      <div class="seg" role="group" aria-label={tr('Period')}>
        {#each PERIODS as [id, name] (id)}
          <button class:on={period === id} aria-pressed={period === id} onclick={() => pickPeriod(id)}>{tr(name)}</button>
        {/each}
      </div>
      <div class="nav">
        <button class="round" onclick={() => step(-1)} aria-label={tr('Earlier')}><Icon name="chevron-left" size={16} /></button>
        <button class="round" onclick={() => step(1)} disabled={!canGoOn} aria-label={tr('Later')}><Icon name="chevron-right" size={16} /></button>
        {#if !isNow}<button class="back-now" onclick={() => (anchor = today)}>{tr('Today')}</button>{/if}
      </div>
      <button class="correct" onclick={() => (correcting = true)}><Icon name="edit" size={15} /> {tr('Correct time')}</button>
    </div>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <!-- The period, and today. -->
  <div class="lead">
    <section class="card sum" in:rise={{ y: 6 }}>
      <span class="label">{tr('Time read')}</span>
      <span class="hero" aria-label={formatReadingTime(total)}>{formatReadingTime(hero.current)}</span>
      <dl class="figures">
        <div><dt>{tr('Books')}</dt><dd>{formatCount(stats?.books_read ?? 0)}</dd></div>
        <div><dt>{tr('Pages')}</dt><dd>{formatCount(pages)}</dd></div>
        <div><dt>{tr('Reading days')}</dt><dd>{formatCount(readingDays)}</dd></div>
        <div><dt>{tr('Per reading day')}</dt><dd>{readingDays ? formatReadingTime(total / readingDays) : '—'}</dd></div>
      </dl>
    </section>

    <section class="card today" in:rise={{ y: 6, delay: 60 }} aria-label={tr('Today')}>
      <svg viewBox="0 0 120 120" class="ring" aria-hidden="true">
        <circle cx="60" cy="60" r="52" class="track" />
        <circle cx="60" cy="60" r="52" class="fill" stroke-dasharray={RING} stroke-dashoffset={RING * (1 - ring.current)} />
      </svg>
      <div class="ring-text">
        <strong>{Math.round(todaySeconds / 60)}</strong>
        <span>{goals.minutes ? tr('of {n} min', { n: goals.minutes }) : tr('min today')}</span>
      </div>
      <div class="streak">
        <span class="flame" class:lit={streak.current > 0}><Icon name="fire" size={18} /></span>
        <span>
          <strong>{trn(streak.current, '{n} day in a row', '{n} days in a row')}</strong>
          <small>{tr('Best: {n}', { n: trn(streak.longest, '{n} day', '{n} days') })}</small>
        </span>
      </div>
    </section>
  </div>

  <!-- Goals: each says how it goes, and can be changed. -->
  <section class="card goals" in:rise={{ y: 6, delay: 100 }}>
    <div class="goal">
      <div class="goal-top">
        <span class="goal-name">{tr('Books in {year}', { year: thisYear })}</span>
        <button class="link" aria-label={tr('Goal: {name}', { name: tr('Books in {year}', { year: thisYear }) })} onclick={() => editGoal('books')}>{goals.books ? tr('Change') : tr('Set')}</button>
      </div>
      {#if goals.books}
        <span class="goal-value">{formatCount(finishedThisYear)} <small>{tr('of {goal}', { goal: formatCount(goals.books) })}</small></span>
        <div class="bar-track" role="meter" aria-label={tr('Books in {year}', { year: thisYear })} aria-valuemin={0} aria-valuemax={goals.books} aria-valuenow={finishedThisYear}>
          <span style:width="{Math.min(1, finishedThisYear / goals.books) * 100}%"></span>
        </div>
        <span class="goal-note">
          {#if finishedThisYear >= goals.books}{tr('Goal reached')}{:else}{tr('{n} to go', { n: goals.books - finishedThisYear })}, {onTrack ? tr('on track') : tr('a little behind')}{/if}
        </span>
      {:else}
        <span class="goal-value">{formatCount(finishedThisYear)} <small>{tr('finished')}</small></span>
        <span class="goal-note">{tr('Set how many books you want to finish this year.')}</span>
      {/if}
    </div>

    <div class="goal">
      <div class="goal-top">
        <span class="goal-name">{tr('Every day')}</span>
        <button class="link" aria-label={tr('Goal: {name}', { name: tr('Every day') })} onclick={() => editGoal('minutes')}>{goals.minutes ? tr('Change') : tr('Set')}</button>
      </div>
      <span class="goal-value">{goals.minutes ? tr('{n} min', { n: goals.minutes }) : '—'}</span>
      <div class="week-dots" role="img" aria-label={tr('{n} of 7 days this week', { n: metDays })}>
        {#each thisWeek as d, i (d)}
          {@const s = recentByDay.get(d)?.seconds ?? 0}
          <span class="dot" class:met={goals.minutes ? s >= goals.minutes * 60 : s > 0} class:some={s > 0} class:now={d === today} class:later={d > today}>{WEEKDAY_LETTERS[i]}</span>
        {/each}
      </div>
      <span class="goal-note">{goals.minutes ? tr('{n} of 7 days this week', { n: metDays }) : tr('Set the minutes you want to read each day.')}</span>
    </div>

    <div class="goal">
      <div class="goal-top">
        <span class="goal-name">{tr('Pages this week')}</span>
        <button class="link" aria-label={tr('Goal: {name}', { name: tr('Pages this week') })} onclick={() => editGoal('pages')}>{goals.pages ? tr('Change') : tr('Set')}</button>
      </div>
      <span class="goal-value">{formatCount(weekPages)}{#if goals.pages} <small>{tr('of {goal}', { goal: formatCount(goals.pages) })}</small>{/if}</span>
      {#if goals.pages}
        <div class="bar-track" role="meter" aria-label={tr('Pages this week')} aria-valuemin={0} aria-valuemax={goals.pages} aria-valuenow={weekPages}>
          <span style:width="{Math.min(1, weekPages / goals.pages) * 100}%"></span>
        </div>
        <span class="goal-note">{weekPages >= goals.pages ? tr('Goal reached') : tr('{n} to go', { n: goals.pages - weekPages })}</span>
      {:else}
        <span class="goal-note">{tr('Set the pages you want to read each week.')}</span>
      {/if}
    </div>
  </section>

  <!-- The days of the period. -->
  <section class="card days" in:rise={{ y: 6, delay: 140 }}>
    <div class="card-head">
      <h2>{period === 'week' ? tr('Day by day') : tr('Reading days')}</h2>
      {#if period !== 'week'}
        <div class="legend" aria-hidden="true">
          {tr('Less')}
          {#each [0, 1, 2, 3, 4] as l (l)}<span class="sq l{l}"></span>{/each}
          {tr('More')}
        </div>
      {/if}
    </div>

    {#if period === 'week'}
      <div class="week-chart" role="img" aria-label={tr('Reading time each day of the week')}>
        {#if goals.minutes}
          <span class="goal-line" style:top="calc(30px + 180px * {1 - (goals.minutes * 60) / weekMax})"><span>{tr('{n} min', { n: goals.minutes })}</span></span>
        {/if}
        {#each week as d, i (d)}
          {@const r = byDay.get(d)}
          <div class="wday" class:now={d === today} class:later={d > today}>
            <span class="wtime">{r?.seconds ? formatReadingTime(r.seconds) : ''}</span>
            <div class="wbar-box">
              <span class="wbar" class:met={goals.minutes > 0 && (r?.seconds ?? 0) >= goals.minutes * 60} style:height="{((r?.seconds ?? 0) / weekMax) * 100}%" style:--d="{i * 50}ms"></span>
            </div>
            <span class="wname">{WEEKDAYS[i]}</span>
            <span class="wdate">{Number(d.slice(8))}</span>
          </div>
        {/each}
      </div>
    {:else if period === 'month'}
      {@const m = Number(bounds.from.slice(5, 7)) - 1}
      <div class="month-big">
        {#each WEEKDAYS as w (w)}<span class="head">{w}</span>{/each}
        {#each monthGrid(year, m).flat() as d, i (d ?? `x${i}`)}
          {#if d}
            {@const r = byDay.get(d)}
            <span
              class="mday l{level(r?.seconds ?? 0)}"
              class:now={d === today}
              class:later={d > today}
              role="presentation"
              onpointerenter={(e) => dayTip(e, d, r)}
              onpointerleave={hideTip}
            >
              <span class="num">{Number(d.slice(8))}</span>
              {#if r?.seconds}<span class="mt">{formatShortTime(r.seconds)}</span>{/if}
            </span>
          {:else}
            <span></span>
          {/if}
        {/each}
      </div>
    {:else}
      <div class="months">
        {#each MONTHS_LONG as name, m (m)}
          {@const future = `${year}-${String(m + 1).padStart(2, '0')}-01` > today}
          <button class="mini" class:later={future} onclick={() => openMonth(m)} aria-label={tr('{month}: {time}', { month: name, time: formatReadingTime(months[m].seconds) })}>
            <span class="mini-head"><span class="mini-name">{name}</span><span class="mini-time">{months[m].seconds ? formatShortTime(months[m].seconds) : ''}</span></span>
            <span class="mini-grid">
              {#each monthGrid(year, m).flat() as d, i (d ?? `x${i}`)}
                {#if d}
                  {@const r = byDay.get(d)}
                  <span class="sq l{level(r?.seconds ?? 0)}" class:now={d === today} class:later={d > today} role="presentation" onpointerenter={(e) => dayTip(e, d, r)} onpointerleave={hideTip}></span>
                {:else}
                  <span></span>
                {/if}
              {/each}
            </span>
          </button>
        {/each}
      </div>
    {/if}
    {#if period !== 'week'}
      <p class="note">{tr('Shades: under {a} min, under {b}, under {c}, an hour or more.', { a: LEVELS[1], b: LEVELS[2], c: LEVELS[3] })}</p>
    {/if}
  </section>

  {#if period === 'year'}
    <section class="card" in:rise={{ y: 6, delay: 180 }}>
      <div class="card-head">
        <h2>{tr('Time per month')}</h2>
        <button class="link" onclick={() => (showTable = !showTable)} aria-pressed={showTable}>
          {showTable ? tr('Show chart') : tr('Show table')}
        </button>
      </div>
      {#if showTable}
        <table>
          <thead><tr><th>{tr('Month')}</th><th>{tr('Time')}</th><th>{tr('Pages')}</th><th>{tr('Reading days')}</th></tr></thead>
          <tbody>
            {#each months as m (m.month)}
              <tr><td>{MONTHS_LONG[m.month]}</td><td>{formatReadingTime(m.seconds)}</td><td>{formatCount(m.pages)}</td><td>{m.days}</td></tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <div class="chart-box" bind:clientWidth={chartWidth}>
          <svg class="chart" width={chartWidth} height={CHART_H + 30} role="img" aria-label={tr('Reading time per month in {year}', { year })}>
            {#each [0, 0.5, 1] as f (f)}
              {@const y = CHART_H - f * (CHART_H - 16)}
              <line class="grid-line" x1={AXIS_W} x2={chartWidth} y1={y} y2={y} />
              <text class="axis" x="32" y={y + 4} text-anchor="end">{formatShortTime(monthMax * f)}</text>
            {/each}
            {#each months as m (m.month)}
              {@const h = (m.seconds / monthMax) * (CHART_H - 16)}
              {@const x = AXIS_W + m.month * SLOT + (SLOT - COL_W) / 2}
              <g
                class="col"
                role="presentation"
                onpointerenter={(e) => showTip(e, formatReadingTime(m.seconds), `${MONTHS_LONG[m.month]} ${year}, ${trn(m.days, '{n} day', '{n} days')}`)}
                onpointerleave={hideTip}
              >
                <rect class="hit" x={AXIS_W + m.month * SLOT} y="0" width={SLOT} height={CHART_H} />
                {#if h > 0}
                  <path
                    class="bar"
                    style:--d="{m.month * 40}ms"
                    d="M{x},{CHART_H} V{CHART_H - h + Math.min(4, h)} q0,-{Math.min(4, h)} {Math.min(4, h)},-{Math.min(4, h)} H{x + COL_W - Math.min(4, h)} q{Math.min(4, h)},0 {Math.min(4, h)},{Math.min(4, h)} V{CHART_H} Z"
                  />
                {/if}
                {#if m === busiest && m.seconds > 0}
                  <text class="value" x={x + COL_W / 2} y={CHART_H - h - 6} text-anchor="middle">{formatShortTime(m.seconds)}</text>
                {/if}
                <text class="axis" x={x + COL_W / 2} y={CHART_H + 18} text-anchor="middle">{MONTHS[m.month]}</text>
              </g>
            {/each}
            <line class="baseline" x1={AXIS_W} x2={chartWidth} y1={CHART_H} y2={CHART_H} />
          </svg>
        </div>
      {/if}
    </section>
  {/if}

  {#if stats && stats.finished.length}
    <section class="card" in:rise={{ y: 6, delay: 200 }}>
      <div class="card-head"><h2>{tr('Finished')}</h2><span class="count">{stats.finished.length}</span></div>
      <div class="shelf">
        {#each stats.finished as f, i (f.book.id)}
          <button class="finished" onclick={() => onopen(f.book)} title="{f.book.title}, {formatDate(f.finished_at)}" in:rise={{ delay: Math.min(i, 12) * 30 }}>
            <span class="cover"><BookCover title={f.book.title} author={f.book.authors[0]} coverKey={f.book.cover_key} /></span>
            <span class="when">{formatDate(f.finished_at)}</span>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if stats && (stats.top_books.length || stats.top_authors.length)}
    <div class="two">
      <section class="card" in:rise={{ y: 6, delay: 240 }}>
        <h2>{tr('Most read')}</h2>
        <ol class="ranking">
          {#each stats.top_books as b (b.book.id)}
            <li>
              <button class="rank-row" onclick={() => onopen(b.book)}>
                <span class="mini-cover"><BookCover title={b.book.title} coverKey={b.book.cover_key} bare /></span>
                <span class="rank-text">
                  <span class="rank-name">{b.book.title}</span>
                  <span class="rank-bar"><span style:width="{(b.seconds / topBookMax) * 100}%"></span></span>
                </span>
                <span class="rank-value">{formatReadingTime(b.seconds)}</span>
              </button>
            </li>
          {/each}
        </ol>
      </section>
      <section class="card" in:rise={{ y: 6, delay: 280 }}>
        <h2>{tr('Authors')}</h2>
        <ol class="ranking">
          {#each stats.top_authors as a (a.name)}
            <li class="rank-row static">
              <span class="rank-text">
                <span class="rank-name">{a.name}</span>
                <span class="rank-bar"><span style:width="{(a.seconds / topAuthorMax) * 100}%"></span></span>
              </span>
              <span class="rank-value">{formatReadingTime(a.seconds)}</span>
            </li>
          {/each}
        </ol>
      </section>
    </div>
  {:else if stats}
    <div class="empty">
      <Icon name="reading" size={26} />
      <p>{isNow ? tr('Open a book and start reading: your time and streaks show up here.') : tr('Nothing was read in this period.')}</p>
    </div>
  {/if}
</div>

{#if tip}
  <div class="tip" role="tooltip" style:left="{tip.x}px" style:top="{tip.y}px">
    <strong>{tip.value}</strong>
    <span>{tip.label}</span>
  </div>
{/if}

{#if correcting}
  <ReadingLog from={bounds.from} to={bounds.to} title={periodName} onclose={() => (correcting = false)} />
{/if}

<style>
  .screen {
    height: 100%;
    overflow-y: auto;
    padding: 24px 28px 48px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 14px 20px;
    margin-bottom: 4px;
  }

  .titles {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  h1 {
    margin: 0;
    font-family: var(--serif);
    font-size: 28px;
    font-weight: 600;
  }

  .period-name {
    font-size: 15px;
    font-weight: 600;
    color: var(--accent);
  }

  .period-name::first-letter {
    text-transform: uppercase;
  }

  h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
  }

  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .seg {
    display: flex;
    padding: 3px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
  }

  .seg button {
    padding: 6px 14px;
    border: none;
    border-radius: 9px;
    background: none;
    color: var(--muted);
    font-size: 13px;
    font-weight: 500;
  }

  .seg button.on {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }

  .nav {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .round {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 50%;
    background: var(--surface);
    color: var(--text);
  }

  .round:disabled {
    opacity: 0.35;
  }

  .back-now,
  .correct {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 7px 13px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    color: var(--text);
    font-size: 13px;
  }

  .round:hover:not(:disabled),
  .back-now:hover,
  .correct:hover {
    border-color: var(--accent);
  }

  .card {
    padding: 18px 20px;
    border: 1px solid var(--border);
    border-radius: 18px;
    background: var(--surface);
  }

  .card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 14px;
  }

  .label {
    font-size: 13px;
    color: var(--muted);
  }

  .link {
    padding: 2px 0;
    border: none;
    background: none;
    color: var(--accent);
    font-size: 12.5px;
    font-weight: 600;
  }

  .link:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  /* ── The period and today ── */
  .lead {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 16px;
  }

  .sum {
    display: flex;
    flex-direction: column;
    gap: 4px;
    background:
      radial-gradient(120% 140% at 100% 0%, color-mix(in srgb, var(--accent) 16%, transparent), transparent 55%),
      var(--surface);
  }

  .hero {
    font-size: 56px;
    font-weight: 650;
    line-height: 1.05;
    letter-spacing: -0.025em;
    font-variant-numeric: tabular-nums;
  }

  .figures {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
    margin: 18px 0 0;
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }

  .figures div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .figures dt {
    font-size: 12px;
    color: var(--muted);
  }

  .figures dd {
    margin: 0;
    font-size: 20px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }

  .today {
    position: relative;
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr);
    align-items: center;
    gap: 18px;
  }

  .ring {
    grid-row: 1 / 3;
    width: 120px;
    height: 120px;
    rotate: -90deg;
  }

  .ring circle {
    fill: none;
    stroke-width: 10;
  }

  .track {
    stroke: var(--surface-2);
  }

  .fill {
    stroke: var(--accent);
    stroke-linecap: round;
  }

  .ring-text {
    position: absolute;
    left: 20px;
    top: 50%;
    width: 120px;
    translate: 0 -50%;
    display: flex;
    flex-direction: column;
    align-items: center;
    pointer-events: none;
  }

  .ring-text strong {
    font-size: 30px;
    font-weight: 650;
    line-height: 1;
    font-variant-numeric: tabular-nums;
  }

  .ring-text span {
    margin-top: 3px;
    font-size: 11.5px;
    color: var(--muted);
  }

  .streak {
    display: flex;
    align-items: center;
    gap: 11px;
  }

  .streak > span:last-child {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .streak strong {
    font-size: 15px;
    font-weight: 650;
  }

  .streak small {
    font-size: 12.5px;
    color: var(--muted);
  }

  .flame {
    display: grid;
    place-items: center;
    flex: none;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: var(--surface-2);
    color: var(--muted);
  }

  .flame.lit {
    background: var(--accent-soft);
    color: var(--accent);
  }

  /* ── Goals ── */
  .goals {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    padding: 0;
  }

  .goal {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 18px 20px;
  }

  .goal + .goal {
    border-left: 1px solid var(--border);
  }

  .goal-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .goal-name {
    font-size: 13px;
    color: var(--muted);
  }

  .goal-value {
    font-size: 26px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }

  .goal-value small {
    font-size: 14px;
    font-weight: 500;
    color: var(--muted);
  }

  .goal-note {
    font-size: 12.5px;
    color: var(--muted);
  }

  .bar-track {
    height: 8px;
    overflow: hidden;
    border-radius: 999px;
    background: var(--surface-2);
  }

  .bar-track span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.6s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .week-dots {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 5px;
  }

  .dot {
    display: grid;
    place-items: center;
    aspect-ratio: 1;
    max-width: 30px;
    border-radius: 50%;
    background: var(--surface-2);
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
  }

  .dot.some {
    background: color-mix(in srgb, var(--accent) 30%, var(--surface-2));
    color: var(--text);
  }

  .dot.met {
    background: var(--accent);
    color: var(--bg);
  }

  .dot.now {
    box-shadow: 0 0 0 2px var(--surface), 0 0 0 3.5px var(--accent);
  }

  .dot.later {
    opacity: 0.45;
  }

  /* ── Days ── */
  .legend {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--muted);
  }

  .legend .sq {
    width: 11px;
    height: 11px;
  }

  .l0 {
    background: var(--surface-2);
  }
  .l1 {
    background: color-mix(in srgb, var(--accent) 30%, var(--surface-2));
  }
  .l2 {
    background: color-mix(in srgb, var(--accent) 55%, var(--surface-2));
  }
  .l3 {
    background: color-mix(in srgb, var(--accent) 78%, var(--surface-2));
  }
  .l4 {
    background: var(--accent);
  }

  .note {
    margin: 12px 0 0;
    font-size: 11.5px;
    color: var(--muted);
  }

  /* Week: one column a day. */
  .week-chart {
    position: relative;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 10px;
    padding-top: 8px;
  }

  .goal-line {
    position: absolute;
    left: 0;
    right: 0;
    height: 0;
    border-top: 1.5px dashed color-mix(in srgb, var(--accent) 60%, transparent);
    pointer-events: none;
  }

  .goal-line span {
    position: absolute;
    right: 0;
    bottom: 3px;
    font-size: 11px;
    color: var(--accent);
  }

  .wday {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  .wtime {
    height: 16px;
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .wbar-box {
    display: flex;
    align-items: flex-end;
    width: 100%;
    max-width: 64px;
    height: 180px;
    border-radius: 12px;
    background: var(--surface-2);
  }

  .wbar {
    width: 100%;
    min-height: 0;
    border-radius: 12px;
    background: color-mix(in srgb, var(--accent) 60%, var(--surface-2));
    transform-origin: bottom;
    animation: grow 0.6s cubic-bezier(0.22, 1, 0.36, 1) both;
    animation-delay: var(--d);
  }

  .wbar.met {
    background: var(--accent);
  }

  .wname {
    font-size: 12.5px;
    font-weight: 600;
  }

  .wdate {
    margin-top: -4px;
    font-size: 11.5px;
    color: var(--muted);
  }

  .wday.now .wname,
  .wday.now .wdate {
    color: var(--accent);
  }

  .wday.later {
    opacity: 0.45;
  }

  /* Month: a calendar to read. */
  .month-big {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 6px;
  }

  .head {
    padding-bottom: 2px;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    text-align: center;
  }

  .mday {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    min-height: 62px;
    padding: 7px 9px;
    border-radius: 12px;
  }

  .mday.l3,
  .mday.l4 {
    color: var(--bg);
  }

  .num {
    font-size: 13px;
    font-weight: 600;
  }

  .mt {
    align-self: flex-end;
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .mday.now {
    box-shadow: inset 0 0 0 2px var(--text);
  }

  .mday.later {
    opacity: 0.35;
  }

  /* Year: twelve small months, each opens its own. */
  .months {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(176px, 1fr));
    gap: 10px;
  }

  .mini {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px 12px;
    border: 1px solid transparent;
    border-radius: 14px;
    background: color-mix(in srgb, var(--surface-2) 45%, transparent);
    color: var(--text);
    text-align: left;
  }

  .mini:hover {
    border-color: var(--accent);
  }

  .mini.later {
    opacity: 0.5;
  }

  .mini-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }

  .mini-name {
    font-size: 13px;
    font-weight: 600;
  }

  .mini-name::first-letter {
    text-transform: uppercase;
  }

  .mini-time {
    font-size: 12px;
    color: var(--accent);
    font-weight: 600;
  }

  .mini-grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 3px;
  }

  .sq {
    aspect-ratio: 1;
    border-radius: 3px;
  }

  .mini-grid .sq.now {
    box-shadow: 0 0 0 1.5px var(--text);
  }

  .mini-grid .sq.later {
    opacity: 0.4;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 30px 0;
    color: var(--muted);
  }

  .empty p {
    margin: 0;
  }

  .error {
    color: var(--danger);
  }

  @media (max-width: 1000px) {
    .lead {
      grid-template-columns: 1fr;
    }

    .figures {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .goals {
      grid-template-columns: 1fr;
    }

    .goal + .goal {
      border-left: none;
      border-top: 1px solid var(--border);
    }
  }

  @media (max-width: 640px) {
    .screen {
      padding: 16px 16px 40px;
    }

    .hero {
      font-size: 42px;
    }

    .mday {
      min-height: 46px;
      padding: 5px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .bar,
    .wbar,
    .rank-bar span {
      animation: none;
    }
  }

  /* ── Month chart ── */
  .chart-box {
    width: 100%;
  }

  .chart {
    display: block;
    overflow: visible;
  }

  .grid-line {
    stroke: var(--border);
    stroke-width: 1;
  }

  .baseline {
    stroke: var(--border);
    stroke-width: 1;
  }

  .axis {
    fill: var(--muted);
    font-size: 11px;
  }

  .value {
    fill: var(--text);
    font-size: 11px;
    font-weight: 600;
  }

  .hit {
    fill: transparent;
  }

  .bar {
    fill: var(--accent);
    transform-box: fill-box;
    transform-origin: bottom;
    animation: grow 0.6s cubic-bezier(0.22, 1, 0.36, 1) both;
    animation-delay: var(--d);
    transition: filter 0.15s ease;
  }

  .col:hover .bar {
    filter: brightness(1.15);
  }

  @keyframes grow {
    from {
      scale: 1 0;
    }
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    padding: 6px 8px;
    text-align: right;
    border-bottom: 1px solid var(--border);
  }

  th:first-child,
  td:first-child {
    text-align: left;
  }

  th {
    font-weight: 600;
    color: var(--muted);
  }

  /* ── Finished shelf ── */
  .count {
    padding: 2px 9px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
  }

  .shelf {
    display: flex;
    gap: 14px;
    overflow-x: auto;
    padding-bottom: 6px;
  }

  .finished {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 92px;
    padding: 0;
    border: none;
    background: none;
    color: var(--muted);
    font-size: 11px;
    text-align: left;
  }

  .finished .cover {
    display: block;
    width: 92px;
    height: 138px;
    border-radius: 6px;
    overflow: hidden;
    box-shadow: 0 6px 16px rgb(0 0 0 / 0.18);
    transition: transform 0.2s ease;
  }

  .finished:hover .cover {
    transform: translateY(-3px) rotate(-1deg);
  }

  /* ── Rankings ── */
  .two {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(320px, 100%), 1fr));
    gap: 16px;
  }

  .two h2 {
    margin-bottom: 10px;
  }

  .ranking {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .rank-row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px 8px;
    border: none;
    border-radius: 10px;
    background: none;
    color: var(--text);
    text-align: left;
  }

  button.rank-row:hover {
    background: var(--surface-2);
  }

  .mini-cover {
    flex: none;
    width: 24px;
    height: 36px;
    border-radius: 3px;
    overflow: hidden;
  }

  .rank-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .rank-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
  }

  .rank-bar {
    height: 4px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 14%, var(--surface-2));
  }

  .rank-bar span {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--accent);
    animation: fill 0.7s cubic-bezier(0.22, 1, 0.36, 1) both;
    transform-origin: left;
  }

  @keyframes fill {
    from {
      scale: 0 1;
    }
  }

  .rank-value {
    flex: none;
    min-width: 76px;
    text-align: right;
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .tip {
    position: fixed;
    z-index: 70;
    translate: -50% calc(-100% - 8px);
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.2);
    font-size: 12px;
    pointer-events: none;
    white-space: nowrap;
  }

  .tip strong {
    font-size: 13px;
  }

  .tip span {
    color: var(--muted);
  }

</style>
