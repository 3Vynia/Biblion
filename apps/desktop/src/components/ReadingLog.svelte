<script lang="ts">
  // The reading time of a week, month or year, book by book and day by day,
  // to put right: a book left open all night, time counted twice.
  import BookCover from './BookCover.svelte'
  import Icon from './Icon.svelte'
  import { api, errorMessage } from '../lib/api'
  import { confirm, dialog } from '../lib/dialog.svelte'
  import { i18n, tr, trn } from '../lib/i18n.svelte'
  import { library } from '../lib/library.svelte'
  import { dayToDate, formatReadingTime } from '../lib/readingStats'
  import type { ReadingEntry } from '../lib/types'

  interface Props {
    from: string
    to: string
    /** The period, in words. */
    title: string
    onclose: () => void
  }

  let { from, to, title, onclose }: Props = $props()

  let entries = $state<ReadingEntry[] | null>(null)
  let error = $state<string | null>(null)
  // What is being typed, by entry.
  let draft = $state<Record<string, { minutes: string; pages: string }>>({})

  const keyOf = (e: ReadingEntry) => `${e.book.id}|${e.day}`

  async function load() {
    try {
      entries = await api.readingEntries(from, to)
      error = null
    } catch (e) {
      error = errorMessage(e)
    }
  }

  $effect(() => {
    void from
    void to
    void library.revision
    load()
  })

  const days = $derived.by(() => {
    const out: { day: string; seconds: number; items: ReadingEntry[] }[] = []
    for (const e of entries ?? []) {
      const last = out.at(-1)
      if (last?.day === e.day) {
        last.items.push(e)
        last.seconds += e.seconds
      } else out.push({ day: e.day, seconds: e.seconds, items: [e] })
    }
    return out
  })

  const longDay = (day: string) => dayToDate(day).toLocaleDateString(i18n.locale, { weekday: 'long', day: 'numeric', month: 'long' })
  const minutesOf = (e: ReadingEntry) => String(Math.round(e.seconds / 60))
  const valueOf = (e: ReadingEntry) => draft[keyOf(e)] ?? { minutes: minutesOf(e), pages: String(e.pages) }
  const changed = (e: ReadingEntry) => {
    const v = draft[keyOf(e)]
    return !!v && (v.minutes !== minutesOf(e) || v.pages !== String(e.pages))
  }
  const typed = (e: ReadingEntry, field: 'minutes' | 'pages', value: string) => (draft[keyOf(e)] = { ...valueOf(e), [field]: value })

  async function save(e: ReadingEntry) {
    const v = valueOf(e)
    const minutes = Math.max(0, Math.min(1440, Math.round(Number(v.minutes) || 0)))
    const pages = Math.max(0, Math.min(2000, Math.round(Number(v.pages) || 0)))
    const ok = await confirm({
      title: tr('Change the time of “{title}”?', { title: e.book.title }),
      message: tr('{day}: {time} and {pages} instead of {before}.', {
        day: longDay(e.day),
        time: formatReadingTime(minutes * 60),
        pages: trn(pages, '{n} page', '{n} pages'),
        before: formatReadingTime(e.seconds),
      }),
      confirmLabel: tr('Change time'),
    })
    if (!ok) return
    await put(e, minutes * 60, pages)
  }

  async function remove(e: ReadingEntry) {
    const ok = await confirm({
      title: tr('Remove this reading?'),
      message: tr('{time} of “{title}” on {day} stop counting in your statistics.', { time: formatReadingTime(e.seconds), title: e.book.title, day: longDay(e.day) }),
      confirmLabel: tr('Remove'),
      danger: true,
    })
    if (ok) await put(e, 0, 0)
  }

  async function put(e: ReadingEntry, seconds: number, pages: number) {
    try {
      await api.setReading(e.book.id, e.day, seconds, pages)
      delete draft[keyOf(e)]
      library.revision++
    } catch (err) {
      error = errorMessage(err)
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && !dialog.current && onclose()} />

<div class="veil" role="presentation" onclick={onclose}></div>
<aside aria-label={tr('Correct reading time')}>
  <header>
    <div>
      <h2>{tr('Correct reading time')}</h2>
      <p>{title}</p>
    </div>
    <button class="close" onclick={onclose} aria-label={tr('Close')}><Icon name="close" size={18} /></button>
  </header>
  <p class="hint">{tr('For a book left open, or time counted twice. Changes are asked before they are saved.')}</p>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="list">
    {#each days as d (d.day)}
      <section>
        <h3><span>{longDay(d.day)}</span><span class="total">{formatReadingTime(d.seconds)}</span></h3>
        {#each d.items as e (keyOf(e))}
          {@const v = valueOf(e)}
          <div class="entry" class:changed={changed(e)}>
            <span class="cover"><BookCover title={e.book.title} coverKey={e.book.cover_key} bare /></span>
            <span class="name">
              <strong>{e.book.title}</strong>
              <span>{e.book.authors[0] ?? ''}</span>
            </span>
            <label class="field">
              <input type="number" min="0" max="1440" inputmode="numeric" value={v.minutes} oninput={(ev) => typed(e, 'minutes', ev.currentTarget.value)} aria-label={tr('Minutes of “{title}”', { title: e.book.title })} />
              <span>{tr('min')}</span>
            </label>
            <label class="field">
              <input type="number" min="0" max="2000" inputmode="numeric" value={v.pages} oninput={(ev) => typed(e, 'pages', ev.currentTarget.value)} aria-label={tr('Pages of “{title}”', { title: e.book.title })} />
              <span>{tr('pages||field')}</span>
            </label>
            {#if changed(e)}
              <button class="save" onclick={() => save(e)}>{tr('Save')}</button>
            {:else}
              <button class="icon" onclick={() => remove(e)} aria-label={tr('Remove the reading of “{title}”', { title: e.book.title })}><Icon name="trash" size={15} /></button>
            {/if}
          </div>
        {/each}
      </section>
    {:else}
      {#if entries}<p class="none">{tr('Nothing was read in this period.')}</p>{/if}
    {/each}
  </div>
</aside>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 30;
    background: rgb(0 0 0 / 0.35);
    animation: fade 0.2s ease both;
  }

  aside {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 31;
    display: flex;
    flex-direction: column;
    width: min(560px, 100vw);
    border-left: 1px solid var(--border);
    background: var(--bg);
    box-shadow: -20px 0 50px rgb(0 0 0 / 0.25);
    animation: slide 0.28s cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes slide {
    from {
      translate: 40px 0;
      opacity: 0;
    }
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 22px 24px 6px;
  }

  h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 22px;
    font-weight: 600;
  }

  header p {
    margin: 2px 0 0;
    color: var(--accent);
    font-weight: 600;
    font-size: 13.5px;
  }

  .hint {
    margin: 0;
    padding: 0 24px 14px;
    border-bottom: 1px solid var(--border);
    font-size: 13px;
    line-height: 1.5;
    color: var(--muted);
  }

  .close,
  .icon {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border: none;
    border-radius: 10px;
    background: none;
    color: var(--muted);
  }

  .close:hover,
  .icon:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .icon:hover {
    color: var(--danger);
  }

  .list {
    flex: 1;
    overflow-y: auto;
    padding: 8px 16px 30px;
  }

  section {
    padding: 10px 0 4px;
  }

  h3 {
    position: sticky;
    top: -8px;
    z-index: 1;
    display: flex;
    justify-content: space-between;
    margin: 0 0 4px;
    padding: 8px 8px 6px;
    background: var(--bg);
    font-size: 13px;
    font-weight: 600;
  }

  h3 span:first-child::first-letter {
    text-transform: uppercase;
  }

  .total {
    color: var(--muted);
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  .entry {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) auto auto 64px;
    align-items: center;
    gap: 10px;
    padding: 7px 8px;
    border-radius: 12px;
  }

  .entry:hover,
  .entry.changed {
    background: var(--surface);
  }

  .cover {
    width: 26px;
    height: 38px;
    overflow: hidden;
    border-radius: 3px;
  }

  .name {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .name strong,
  .name span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name strong {
    font-size: 13.5px;
    font-weight: 600;
  }

  .name span {
    font-size: 12px;
    color: var(--muted);
  }

  .field {
    display: flex;
    align-items: baseline;
    gap: 5px;
    font-size: 12px;
    color: var(--muted);
  }

  .field input {
    width: 58px;
    padding: 5px 7px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    color: var(--text);
    font: inherit;
    font-size: 13px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .field input:focus {
    border-color: var(--accent);
    outline: none;
  }

  .save {
    padding: 6px 0;
    border: none;
    border-radius: 9px;
    background: var(--accent);
    color: var(--bg);
    font-size: 12.5px;
    font-weight: 600;
  }

  .entry .icon {
    justify-self: end;
  }

  .none {
    padding: 40px 8px;
    color: var(--muted);
    text-align: center;
  }

  .error {
    margin: 10px 24px 0;
    color: var(--danger);
  }

  @media (prefers-reduced-motion: reduce) {
    aside,
    .veil {
      animation: none;
    }
  }
</style>
