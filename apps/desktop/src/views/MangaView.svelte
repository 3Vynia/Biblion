<script lang="ts">
  // Manga: turned on once, then the engine looks after itself. Two places:
  // searching every chosen source at once, and choosing the sources.
  import { onMount, tick } from 'svelte'
  import DownloadProgress from '../components/DownloadProgress.svelte'
  import Icon from '../components/Icon.svelte'
  import MangaSeries from '../components/MangaSeries.svelte'
  import MangaSource from '../components/MangaSource.svelte'
  import Select from '../components/Select.svelte'
  import { api, errorMessage } from '../lib/api'
  import { confirm } from '../lib/dialog.svelte'
  import { downloads } from '../lib/downloads.svelte'
  import { formatBytes, languageName } from '../lib/format'
  import { i18n, tr } from '../lib/i18n.svelte'
  import { manga } from '../lib/manga.svelte'
  import { rise } from '../lib/motion'
  import type { BookId, MangaExtension } from '../lib/types'

  let { onopen }: { onopen: (id: BookId) => void } = $props()

  let tab = $state<'search' | 'sources'>('search')
  let text = $state('')
  let field = $state<HTMLInputElement>()
  let address = $state('')
  let adding = $state(false)
  let addError = $state<string | null>(null)
  let turnError = $state<string | null>(null)
  let filter = $state('')
  let language = $state('')
  let changeError = $state<string | null>(null)
  let shown = $state(60)

  const item = $derived(downloads.items.find((d) => d.kind === 'suwayomi' && d.state !== 'done'))
  const done = $derived(downloads.items.some((d) => d.kind === 'suwayomi' && d.state === 'done'))
  const engine = $derived(manga.engine)

  onMount(() => {
    manga.load().catch((e) => (turnError = errorMessage(e)))
  })

  // Once the engine is downloaded, it is there: its lists come next.
  $effect(() => {
    if (done && engine && !engine.installed) void manga.refresh()
  })
  $effect(() => {
    if (manga.enabled && manga.ready && !manga.known && !manga.loading && !manga.error) void manga.know()
  })
  // First visit with sources: what is popular, to start with.
  $effect(() => {
    if (manga.known && manga.searched === null && manga.shownSources.length) void manga.search('')
  })
  // Nothing to search yet: the sources are where to begin.
  $effect(() => {
    if (manga.known && !manga.lists.length) tab = 'sources'
  })

  async function turnOn() {
    turnError = null
    try {
      await manga.set(true)
    } catch (e) {
      turnError = errorMessage(e)
    }
  }

  function search(e: SubmitEvent) {
    e.preventDefault()
    void manga.search(text)
  }

  async function addList(e: SubmitEvent) {
    e.preventDefault()
    if (!address.trim()) return
    const ok = await confirm({
      title: tr('Add this list of extensions?'),
      message: tr('Extensions are small programs made by other people. They run on this computer, inside the manga engine, and reach the sites they read. Add only lists you trust. What you download from those sites is up to you and the law of your country.'),
      confirmLabel: tr('Add list'),
    })
    if (!ok) return
    adding = true
    addError = null
    try {
      await manga.addList(address)
      address = ''
    } catch (err) {
      addError = errorMessage(err)
    } finally {
      adding = false
    }
  }

  async function removeList(name: string, url: string) {
    const ok = await confirm({
      title: tr('Remove “{name}”?', { name }),
      message: tr('Its extensions stop being offered. Those already added stay until you remove them.'),
      confirmLabel: tr('Remove'),
      danger: true,
    })
    if (ok) await manga.removeList(url).catch((e) => (addError = errorMessage(e)))
  }

  async function change(ext: MangaExtension, how: 'install' | 'uninstall' | 'update') {
    if (how === 'uninstall') {
      const ok = await confirm({
        title: tr('Remove “{name}”?', { name: ext.name }),
        message: tr('Its sources leave the search. You can add it again whenever you want.'),
        confirmLabel: tr('Remove'),
        danger: true,
      })
      if (!ok) return
    }
    changeError = null
    await manga.change(ext, how).catch((e) => (changeError = errorMessage(e)))
  }

  const searchLanguages = $derived([...new Set(manga.shownSources.map((s) => s.lang))].sort())

  function pickLanguage(l: string | null) {
    manga.languages = l === null ? [] : manga.languages.includes(l) ? manga.languages.filter((x) => x !== l) : [...manga.languages, l]
    void manga.search(manga.searched ?? '')
  }

  async function openSearch() {
    tab = 'search'
    await tick()
    field?.focus()
  }

  // The user's own language first; "every language" is one choice away.
  const languages = $derived.by(() => {
    const seen = new Set(manga.shownExtensions.map((e) => e.lang))
    return [...seen].sort((a, b) => (a === 'all' ? -1 : b === 'all' ? 1 : languageName(a).localeCompare(languageName(b))))
  })
  const mine = $derived(i18n.locale.split('-')[0])
  const chosen = $derived(language || (languages.includes(mine) ? mine : '*'))
  const languageOptions = $derived([
    { value: '*', label: tr('Every language') },
    ...languages.map((l) => ({ value: l, label: l === 'all' ? tr('Several languages') : languageName(l) })),
  ])

  const fold = (s: string) => s.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase()
  const extensions = $derived.by(() => {
    const words = fold(filter.trim())
    return manga.shownExtensions
      .filter((e) => chosen === '*' || e.lang === chosen || e.lang === 'all' || e.isInstalled)
      .filter((e) => !words || fold(e.name).includes(words))
      .sort((a, b) => Number(b.isInstalled) - Number(a.isInstalled) || a.name.localeCompare(b.name))
  })
  const added = $derived(manga.shownExtensions.filter((e) => e.isInstalled).length)

  function inSight(node: HTMLElement, path: string | null) {
    let current = path
    const observer = new IntersectionObserver(([e]) => current && (e.isIntersecting ? manga.wantCover(current) : manga.skipCover(current)), { rootMargin: '300px' })
    observer.observe(node)
    return {
      update(next: string | null) {
        current = next
      },
      destroy() {
        observer.disconnect()
        if (current) manga.skipCover(current)
      },
    }
  }

  const host = (url: string) => {
    try {
      return new URL(url).host
    } catch {
      return url
    }
  }

  // When the engine fails, its engine.log says why: one click to find it.
  let logError = $state<string | null>(null)
  async function openLog() {
    logError = null
    try {
      const dir = await api.dataDir()
      const sep = dir.includes('\\') ? '\\' : '/'
      await api.openFolder(dir.replace(/[\\/]+$/, '') + sep + 'suwayomi')
    } catch (e) {
      logError = errorMessage(e)
    }
  }
</script>

<div class="screen">
  <header in:rise={{ y: 6 }}>
    <div>
      <h1>{tr('Manga')}</h1>
    </div>
    {#if manga.enabled && manga.ready}
      <div class="segmented" role="tablist" aria-label={tr('Manga')}>
        <button role="tab" aria-selected={tab === 'search' && !manga.opened && !manga.browsing} class:on={tab === 'search' && !manga.opened && !manga.browsing} onclick={() => (manga.close(), manga.stopBrowsing(), openSearch())}><Icon name="search" size={14} /> {tr('Search')}</button>
        <button role="tab" aria-selected={tab === 'sources' && !manga.opened && !manga.browsing} class:on={tab === 'sources' && !manga.opened && !manga.browsing} onclick={() => (manga.close(), manga.stopBrowsing(), (tab = 'sources'))}>
          <Icon name="panels" size={14} />
          {tr('Sources')}
          {#if added}<span class="count">{added}</span>{/if}
        </button>
      </div>
    {/if}
  </header>

  {#if !engine}
    <div class="shelves" aria-hidden="true">
      {#each { length: 2 } as _, k (k)}
        <section class="shelf"><div class="ghost-head"><span class="sk ghost-mark"></span><span class="sk ghost-title"></span></div><div class="row">{#each { length: 7 } as _, i (i)}<div class="manga ghost"><span class="cover"></span><span class="line"></span></div>{/each}</div></section>
      {/each}
    </div>
  {:else if !manga.enabled}
    <div class="intro" in:rise={{ y: 10 }}>
      <div class="glow"><Icon name="panels" size={40} strokeWidth={1.4} /></div>
      <h2>{tr('Manga, manhwa and comics')}</h2>
      <p>{tr('Search the sites you choose, all at once, and read what you find.')}</p>
      <p class="hint">
        {tr('Turning it on downloads the manga engine ({size}) once; after that it starts and rests by itself. Biblion brings no sources: you add the ones you want. You can turn it off in Settings.', { size: formatBytes(engine.size) })}
      </p>
      <button class="primary" onclick={turnOn}>{tr('Turn on manga')}</button>
      {#if turnError}<p class="error">{turnError}</p><button class="ghost log-btn" onclick={openLog}><Icon name="folder" size={15} /> {tr('Open the engine log folder')}</button>{#if logError}<p class="hint">{logError}</p>{/if}{/if}
    </div>
  {:else if !engine.offered}
    <div class="intro" in:rise={{ y: 10 }}>
      <div class="glow"><Icon name="panels" size={40} strokeWidth={1.4} /></div>
      <h2>{tr('Not on this system yet')}</h2>
      <p>{tr('Manga works on Linux and Windows, on 64-bit computers.')}</p>
    </div>
  {:else if !manga.ready}
    <div class="intro" in:rise={{ y: 10 }}>
      <div class="glow"><Icon name="panels" size={40} strokeWidth={1.4} /></div>
      <h2>{tr('Getting manga ready')}</h2>
      <p>{tr('The manga engine is downloaded once, and checked before it is used.')}</p>
      {#if item}
        <div class="progress"><DownloadProgress {item} /></div>
      {/if}
      {#if !item || item.state === 'failed' || item.state === 'paused'}
        <button class="primary" onclick={() => manga.retryEngine()}>{item ? tr('Try again') : tr('Download')}</button>
      {/if}
    </div>
  {:else if manga.opened}
    <MangaSeries {onopen} />
  {:else if manga.browsing}
    <MangaSource {inSight} />
  {:else if tab === 'search'}
    <form class="bar" onsubmit={search} in:rise={{ y: 6 }}>
      <label class="field">
        <Icon name="search" size={16} />
        <input bind:this={field} bind:value={text} data-view-search placeholder={tr('Search in your sources')} aria-label={tr('Search in your sources')} spellcheck="false" />
      </label>
      <button class="primary" type="submit" disabled={!manga.shownSources.length}>{tr('Search')}</button>
    </form>
    {#if searchLanguages.length > 1}
      <div class="langs" role="group" aria-label={tr('Languages')}>
        <button class="lang" class:on={!manga.languages.length} aria-pressed={!manga.languages.length} onclick={() => pickLanguage(null)}>{tr('Every language')}</button>
        {#each searchLanguages as l (l)}
          <button class="lang" class:on={manga.languages.includes(l)} aria-pressed={manga.languages.includes(l)} onclick={() => pickLanguage(l)}>
            {l === 'all' ? tr('Several languages') : languageName(l)}
          </button>
        {/each}
      </div>
    {/if}

    {#if manga.loading && !manga.known}
      <div class="shelves" role="status" aria-label={tr('Waking up the manga engine…')}>
        <p class="lead">{tr('Waking up the manga engine…')}</p>
        {#each { length: 3 } as _, k (k)}
          <section class="shelf" aria-hidden="true">
            <div class="ghost-head"><span class="sk ghost-mark"></span><span class="sk ghost-title"></span></div>
            <div class="row">{#each { length: 7 } as _, i (i)}<div class="manga ghost"><span class="cover" style:animation-delay="{i * 80}ms"></span><span class="line"></span></div>{/each}</div>
          </section>
        {/each}
      </div>
    {:else if manga.error}
      <div class="center"><p class="error">{manga.error}</p><div class="fail-actions"><button onclick={() => manga.know()}>{tr('Try again')}</button><button class="ghost" onclick={openLog} title={tr('The file engine.log tells what went wrong. Send it along when you ask for help.')}><Icon name="folder" size={15} /> {tr('Open the engine log folder')}</button></div>{#if logError}<p class="hint">{logError}</p>{/if}</div>
    {:else if !manga.shownSources.length}
      <div class="intro">
        <div class="glow"><Icon name="search" size={36} strokeWidth={1.4} /></div>
        <h2>{tr('No sources yet')}</h2>
        <p>{tr('Add the sites you want to search, and they appear here together.')}</p>
        <button class="primary" onclick={() => (tab = 'sources')}>{tr('Choose sources')}</button>
      </div>
    {:else}
      <div class="shelves">
        <p class="lead">{manga.searched ? tr('Results for “{text}”', { text: manga.searched }) : tr('Popular now')}</p>
        {#each manga.shelves as shelf (shelf.source.id)}
          {#if shelf.state !== 'done' || shelf.items.length}
            <section class="shelf" aria-label={shelf.source.displayName}>
              <h3>
                <span class="mark" use:inSight={shelf.source.iconUrl}>
                  {#if manga.covers[shelf.source.iconUrl]}<img src={manga.covers[shelf.source.iconUrl]} alt="" />{:else}{shelf.source.name.slice(0, 1)}{/if}
                </span>
                {shelf.source.name}
                <small>{shelf.source.lang === 'all' ? tr('Several languages') : languageName(shelf.source.lang)}</small>
                <button class="ghost see" onclick={() => manga.browse(shelf.source)}>{tr('Open source')} <Icon name="chevron-right" size={14} /></button>
              </h3>
              {#if shelf.state === 'error'}
                <p class="trouble"><Icon name="info" size={15} /> {shelf.error}</p>
              {:else}
                <div class="row">
                  {#if shelf.state === 'loading'}
                    {#each { length: 6 } as _}
                      <div class="manga ghost" aria-hidden="true"><span class="cover"></span><span class="line"></span></div>
                    {/each}
                  {:else}
                    {#each shelf.items as m (m.id)}
                      <button class="manga" title={m.title} onclick={() => manga.open(m)}>
                        <span class="cover" use:inSight={m.thumbnailUrl}>
                          {#if m.thumbnailUrl && manga.covers[m.thumbnailUrl]}
                            <img src={manga.covers[m.thumbnailUrl]} alt="" draggable="false" />
                          {:else}
                            <span class="fallback">{m.title}</span>
                          {/if}
                        </span>
                        <span class="name">{m.title}</span>
                        {#if m.author}<small>{m.author}</small>{/if}
                      </button>
                    {/each}
                  {/if}
                </div>
              {/if}
            </section>
          {/if}
        {/each}
        {#if manga.shelves.length && manga.shelves.every((s) => s.state === 'done' && !s.items.length)}
          <p class="hint none">{tr('Nothing found in your sources.')}</p>
        {/if}
      </div>
    {/if}
  {:else}
    <div class="sources" in:rise={{ y: 6 }}>
      {#if manga.shownSources.length}
        <section class="mine" aria-label={tr('Your sources')}>
          <h2>{tr('Your sources')}</h2>
          <div class="tiles">
            {#each manga.shownSources as s (s.id)}
              <button class="tile" onclick={() => manga.browse(s)}>
                <span class="mark" use:inSight={s.iconUrl}>
                  {#if manga.covers[s.iconUrl]}<img src={manga.covers[s.iconUrl]} alt="" />{:else}{s.name.slice(0, 1)}{/if}
                </span>
                <span class="what"><strong>{s.name}</strong><small>{s.lang === 'all' ? tr('Several languages') : languageName(s.lang)}</small></span>
                <Icon name="chevron-right" size={15} />
              </button>
            {/each}
          </div>
        </section>
      {/if}

      <section class="lists" aria-label={tr('Extension lists')}>
        <div>
          <h2>{manga.lists.length ? tr('Your extension lists') : tr('First, a list of extensions')}</h2>
          <p class="hint">{tr('Each source comes from an extension, and extensions come from lists that other people keep. Biblion brings none: paste the address of a list you trust.')}</p>
        </div>
        {#each manga.lists as l (l.indexUrl)}
          <div class="list">
            <Icon name="globe" size={15} />
            <span><strong>{l.name}</strong><small>{host(l.indexUrl)}</small></span>
            <button class="ghost bin" onclick={() => removeList(l.name, l.indexUrl)} aria-label={tr('Remove “{name}”', { name: l.name })} title={tr('Remove')}><Icon name="trash" size={14} /></button>
          </div>
        {/each}
        <form class="add" onsubmit={addList}>
          <label class="field">
            <Icon name="globe" size={15} />
            <input bind:value={address} placeholder="https://…/index.json" aria-label={tr('Address of the list')} spellcheck="false" disabled={adding} />
          </label>
          <button class="primary" type="submit" disabled={adding || !address.trim()}>{adding ? tr('Adding…') : tr('Add list')}</button>
        </form>
        {#if addError}<p class="error" role="alert">{addError}</p>{/if}
      </section>

      {#if manga.loading && !manga.known}
        <div class="shelves" role="status" aria-label={tr('Waking up the manga engine…')}>
        <p class="lead">{tr('Waking up the manga engine…')}</p>
        {#each { length: 3 } as _, k (k)}
          <section class="shelf" aria-hidden="true">
            <div class="ghost-head"><span class="sk ghost-mark"></span><span class="sk ghost-title"></span></div>
            <div class="row">{#each { length: 7 } as _, i (i)}<div class="manga ghost"><span class="cover" style:animation-delay="{i * 80}ms"></span><span class="line"></span></div>{/each}</div>
          </section>
        {/each}
      </div>
      {:else if manga.error}
        <div class="center"><p class="error">{manga.error}</p><div class="fail-actions"><button onclick={() => manga.know()}>{tr('Try again')}</button><button class="ghost" onclick={openLog} title={tr('The file engine.log tells what went wrong. Send it along when you ask for help.')}><Icon name="folder" size={15} /> {tr('Open the engine log folder')}</button></div>{#if logError}<p class="hint">{logError}</p>{/if}</div>
      {:else if manga.lists.length}
        <div class="tools">
          <label class="field">
            <Icon name="search" size={15} />
            <input bind:value={filter} oninput={() => (shown = 60)} data-view-search placeholder={tr('Find a source')} aria-label={tr('Find a source')} spellcheck="false" />
          </label>
          <Select
            label={tr('Language')}
            value={chosen}
            options={languageOptions}
            onchange={(v) => {
              language = v
              shown = 60
            }}
          />
        </div>
        {#if changeError}<p class="error" role="alert">{changeError}</p>{/if}
        <ul class="extensions">
          {#each extensions.slice(0, shown) as e (e.pkgName)}
            <li class:added={e.isInstalled}>
              <span class="mark" use:inSight={e.iconUrl}>
                {#if manga.covers[e.iconUrl]}<img src={manga.covers[e.iconUrl]} alt="" />{:else}{e.name.slice(0, 1)}{/if}
              </span>
              <span class="what">
                <strong>{e.name}</strong>
                <small>{e.lang === 'all' ? tr('Several languages') : languageName(e.lang)} · {e.versionName}</small>
              </span>
              {#if manga.working[e.pkgName]}
                <span class="spinner small" role="status" aria-label={tr('Working…')}></span>
              {:else if e.isInstalled}
                {#if e.hasUpdate}<button onclick={() => change(e, 'update')}>{tr('Update')}</button>{/if}
                <button class="ghost added-mark" onclick={() => change(e, 'uninstall')} aria-label={tr('Remove “{name}”', { name: e.name })} title={tr('Remove')}>
                  <Icon name="check" size={14} />
                  {tr('Added')}
                </button>
              {:else}
                <button onclick={() => change(e, 'install')} aria-label={tr('Add “{name}”', { name: e.name })}><Icon name="plus" size={14} /> {tr('Add')}</button>
              {/if}
            </li>
          {:else}
            <li class="hint none">{tr('No sources match')}</li>
          {/each}
        </ul>
        {#if extensions.length > shown}
          <button class="more" onclick={() => (shown += 120)}>{tr('Show more')}</button>
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .fail-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    justify-content: center;
  }

  .log-btn,
  .fail-actions .ghost {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }

  .screen {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    container: manga / inline-size;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 12px;
    padding: 22px 28px 14px;
  }

  h1 {
    margin: 2px 0 0;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
  }

  .segmented {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 999px;
    background: var(--surface-2);
  }

  .segmented button {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 14px;
    border: none;
    border-radius: 999px;
    background: none;
    font-size: 13px;
    color: var(--muted);
  }

  .segmented button.on {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
    box-shadow: var(--shadow);
  }

  .count {
    min-width: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-text);
    font-size: 11px;
    line-height: 18px;
    text-align: center;
  }

  .intro,
  .center {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    max-width: 480px;
    margin: auto;
    padding: 24px;
    text-align: center;
  }

  .intro h2,
  .intro p,
  .center p {
    margin: 0;
  }

  .intro .primary {
    margin-top: 10px;
  }

  .progress {
    width: min(360px, 100%);
    margin-top: 8px;
    text-align: left;
  }

  /* A halo of print dots: the screentone of a manga page. */
  .glow {
    display: grid;
    place-items: center;
    width: 128px;
    height: 128px;
    border-radius: 50%;
    color: var(--accent);
    background:
      radial-gradient(closest-side, color-mix(in srgb, var(--accent) 26%, transparent), transparent),
      radial-gradient(circle, color-mix(in srgb, var(--accent) 45%, transparent) 1.2px, transparent 1.6px) 0 0 / 7px 7px;
    mask: radial-gradient(closest-side, #000 55%, transparent);
  }

  .bar,
  .add,
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .bar {
    padding: 0 28px 8px;
  }

  .field {
    flex: 1 1 220px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 14px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface);
    color: var(--muted);
  }

  .field:focus-within {
    border-color: var(--accent);
  }

  .field input {
    flex: 1;
    min-width: 0;
    padding: 9px 0;
    border: none;
    outline: none;
    background: none;
    color: var(--text);
  }

  .shelves {
    display: flex;
    flex-direction: column;
    gap: 22px;
    padding: 10px 28px 40px;
  }

  .lead {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .shelf h3 {
    display: flex;
    align-items: center;
    gap: 9px;
    margin: 0 0 10px;
    font-size: 15px;
  }

  .shelf h3 small {
    color: var(--muted);
    font-weight: 400;
    font-size: 12px;
  }

  .mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 26px;
    height: 26px;
    overflow: hidden;
    border-radius: 8px;
    background: var(--surface-2);
    color: var(--accent);
    font-weight: 700;
    font-size: 13px;
  }

  .mark img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .ghost-head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 12px;
  }

  .ghost-mark {
    width: 26px;
    height: 26px;
    border-radius: 8px;
  }

  .ghost-title {
    width: 160px;
    height: 14px;
  }

  .row {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 132px;
    gap: 14px;
    overflow-x: auto;
    padding: 2px 2px 12px;
    scroll-snap-type: x proximity;
  }

  .manga {
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    text-align: left;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    scroll-snap-align: start;
  }

  .manga .cover {
    position: relative;
    display: block;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: 10px;
    background: var(--surface-2);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--text) 10%, transparent),
      0 8px 18px -12px rgb(0 0 0 / 0.5);
    transition:
      transform 0.35s var(--calm, ease),
      box-shadow 0.35s var(--calm, ease);
  }

  .manga:not(.ghost):hover .cover,
  .manga:focus-visible .cover {
    transform: translateY(-3px);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--accent) 50%, transparent),
      0 14px 24px -14px rgb(0 0 0 / 0.6);
  }

  .manga img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .fallback {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 10px;
    background: radial-gradient(circle, color-mix(in srgb, var(--accent) 22%, transparent) 1px, transparent 1.4px) 0 0 / 6px 6px;
    color: var(--muted);
    font-family: var(--serif);
    font-size: 13px;
    text-align: center;
  }

  .manga .name {
    display: -webkit-box;
    overflow: hidden;
    font-size: 13px;
    font-weight: 600;
    line-height: 1.3;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .manga small {
    overflow: hidden;
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .ghost .cover,
  .ghost .line {
    background: linear-gradient(90deg, var(--surface-2), var(--surface), var(--surface-2)) 0 0 / 300% 100%;
    animation: shimmer 1.6s linear infinite;
  }

  .ghost .line {
    height: 12px;
    width: 80%;
    border-radius: 6px;
  }

  @keyframes shimmer {
    to {
      background-position: -300% 0;
    }
  }

  .sources {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 1280px;
    padding: 6px 28px 40px;
  }

  .lists {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: 18px;
    background:
      radial-gradient(120% 140% at 0% 0%, color-mix(in srgb, var(--accent) 10%, transparent), transparent 55%),
      var(--surface);
  }

  .lists h2 {
    margin: 0 0 4px;
    font-family: var(--serif);
    font-size: 19px;
  }

  .lists .hint {
    margin: 0;
  }

  .list {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 4px;
    border-top: 1px solid var(--border);
    color: var(--muted);
  }

  .list span {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .list strong {
    color: var(--text);
  }

  .list small {
    font-size: 12px;
  }

  .extensions {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .extensions li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
    transition: border-color 0.3s var(--calm, ease);
  }

  .extensions li.added {
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
    background: color-mix(in srgb, var(--accent) 6%, var(--surface));
  }

  .extensions .mark {
    width: 34px;
    height: 34px;
    border-radius: 10px;
  }

  .what {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .what strong,
  .what small {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .what small {
    color: var(--muted);
    font-size: 12px;
  }

  .extensions button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex: none;
    padding: 5px 11px;
    font-size: 12px;
  }

  .added-mark {
    color: var(--accent);
  }

  /* Hovering "Added" shows it is also the way back. */
  .added-mark:hover,
  .added-mark:focus-visible {
    color: var(--danger);
  }

  .none {
    grid-column: 1 / -1;
    padding: 20px;
    border: none !important;
    background: none !important;
    text-align: center;
    justify-content: center;
  }

  .more {
    align-self: center;
  }

  .spinner {
    width: 22px;
    height: 22px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  .spinner.small {
    width: 16px;
    height: 16px;
    margin: 0 8px;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .langs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 4px 28px 0;
  }

  .lang {
    padding: 5px 12px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: none;
    color: var(--muted);
    font-size: 12.5px;
  }

  .lang.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--text);
  }

  .see {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-left: auto;
    font-size: 12.5px;
    font-weight: 500;
  }

  .mine h2 {
    margin: 0 0 10px;
    font-family: var(--serif);
    font-size: 19px;
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 8px;
  }

  .tile {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
    color: var(--muted);
    text-align: left;
    transition: border-color 0.25s var(--calm, ease);
  }

  .tile:hover {
    border-color: var(--accent);
  }

  .tile .mark {
    width: 34px;
    height: 34px;
    border-radius: 10px;
  }

  .tile .what {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .tile strong {
    overflow: hidden;
    color: var(--text);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .tile small {
    font-size: 12px;
  }

  .trouble {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    max-width: 640px;
    margin: 0;
    padding: 10px 14px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    color: var(--muted);
    font-size: 13px;
    line-height: 1.45;
  }

  .trouble :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--accent);
  }

  .error {
    margin: 0;
    color: var(--danger);
  }

  .bin {
    padding: 6px;
  }

  @container manga (max-width: 640px) {
    header,
    .bar,
    .shelves,
    .sources {
      padding-inline: 16px;
    }

    .row {
      grid-auto-columns: 112px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .ghost .cover,
    .ghost .line,
    .spinner {
      animation: none;
    }
  }
</style>
