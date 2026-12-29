<script lang="ts">
  // About Biblion: what it is, what is new in each version, what it is made
  // with, how to help, and the details to send with a problem.
  import { openUrl } from '@tauri-apps/plugin-opener'
  import en from '../../../../CHANGELOG.md?raw'
  import es from '../locales/changelog.es.md?raw'
  import logo from '../../src-tauri/icons/icon.svg'
  import { version } from '../../package.json'
  import Icon, { type IconName } from './Icon.svelte'
  import { api } from '../lib/api'
  import { parseChangelog } from '../lib/changelog'
  import ReleaseNotes from './ReleaseNotes.svelte'
  import { i18n, msg, tr } from '../lib/i18n.svelte'
  import { RELEASES, updates } from '../lib/updates.svelte'
  import Switch from './Switch.svelte'

  let { onlicences }: { onlicences: () => void } = $props()

  const REPO = 'https://github.com/3Vynia/Biblion'

  const releases = $derived(parseChangelog(i18n.locale.startsWith('es') ? es : en))
  // The newest first: what is on its way, if this copy has it.
  let open = $state<string | null>(null)
  const shown = $derived(open ?? releases[0]?.version)

  const when = (day: string) => new Date(`${day}T12:00:00`).toLocaleDateString(i18n.locale, { day: 'numeric', month: 'long', year: 'numeric' })

  const PROMISES: { icon: IconName; title: string; text: string }[] = [
    { icon: 'globe', title: msg('Private'), text: msg('No account and no usage data. Whatever uses the internet starts off.') },
    { icon: 'folder', title: msg('Your files stay yours'), text: msg('Books are read where they are, and are only changed when you ask.') },
    { icon: 'pulse', title: msg('Made for big libraries'), text: msg('Quick to open, search and scroll, however many books you have.') },
  ]

  const CREDITS: { name: string; what: string; url: string }[] = [
    { name: 'Tauri', what: msg('The app around it all'), url: 'https://tauri.app' },
    { name: 'Svelte', what: msg('The interface'), url: 'https://svelte.dev' },
    { name: 'SQLite', what: msg('Where the library is kept'), url: 'https://sqlite.org' },
    { name: 'foliate-js', what: msg('Reading EPUB and more'), url: 'https://github.com/johnfactotum/foliate-js' },
    { name: 'pdf.js', what: msg('Reading PDF files'), url: 'https://mozilla.github.io/pdf.js/' },
    { name: 'Supertonic, Kokoro, Pocket TTS', what: msg('The voices that read aloud'), url: `${REPO}#read-aloud` },
    { name: 'VCSL, Karoryfer, FreePats', what: msg('The instruments of the ambience'), url: `${REPO}#a-reading-ambience` },
    { name: 'Wiktionary, FreeDict', what: msg('Dictionaries'), url: 'https://www.wiktionary.org' },
    { name: 'Project Gutenberg, LibriVox', what: msg('Free books and audiobooks'), url: 'https://www.gutenberg.org' },
    { name: 'Open Library, Grand Comics Database', what: msg('Book and comic details'), url: 'https://openlibrary.org' },
  ]

  const HELP: { icon: IconName; title: string; text: string; url: string }[] = [
    { icon: 'info', title: msg('Report a problem'), text: msg('Say what happened and add the details below.'), url: `${REPO}/issues/new` },
    { icon: 'sparkle', title: msg('Suggest an idea'), text: msg('Something you miss, or would do another way.'), url: `${REPO}/issues/new` },
    { icon: 'globe', title: msg('Help translate'), text: msg('Biblion speaks English and Spanish for now.'), url: `${REPO}/tree/master/apps/desktop/src/locales` },
  ]

  $effect(() => {
    updates.load().catch(() => {})
  })

  const dateOf = (s: number) => new Date(s * 1000).toLocaleDateString(i18n.locale, { day: 'numeric', month: 'long', year: 'numeric' })

  let broughtAll = $state(false)
  let bringsBox = $state<HTMLDivElement>()
  /** Taller than its room: then it opens with a button. */
  let broughtTall = $state(false)
  $effect(() => {
    void updates.brings
    if (bringsBox) broughtTall = bringsBox.scrollHeight > 240
  })
  let dataDir = $state('')
  let copied = $state(false)
  $effect(() => {
    api.dataDir().then((d) => (dataDir = d)).catch(() => {})
  })

  const system = $derived.by(() => {
    const ua = navigator.userAgent
    const os = /Windows NT [\d.]+/.exec(ua)?.[0].replace('NT ', '') ?? (/Mac OS X/.test(ua) ? 'macOS' : /Linux[^;)]*/.exec(ua)?.[0] ?? navigator.platform)
    const engine = /AppleWebKit\/[\d.]+/.exec(ua)?.[0] ?? ''
    return { os, engine }
  })

  const details = $derived(
    [`Biblion ${version}`, `${tr('System')}: ${system.os}`, `${tr('Web view')}: ${system.engine}`, `${tr('Interface')}: ${i18n.locale}`, `${tr('Library data')}: ${dataDir}`].join('\n'),
  )

  async function copy() {
    await navigator.clipboard?.writeText(details).catch(() => {})
    copied = true
    setTimeout(() => (copied = false), 1800)
  }

  function follow(e: MouseEvent) {
    const a = (e.target as Element).closest('a[data-external]')
    if (!a) return
    e.preventDefault()
    void openUrl(a.getAttribute('href')!)
  }
</script>

<div class="about">
  <section class="hero">
    <img class="logo" src={logo} alt="" width="76" height="76" />
    <div class="who">
      <h3>Biblion</h3>
      <p>{tr('A local library manager for large collections. Everything stays on this computer.')}</p>
      <div class="tags">
        <span class="tag strong">{tr('version {version}', { version })}</span>
        <span class="tag">{tr('Linux and Windows')}</span>
      </div>
    </div>
    <div class="links">
      <button class="primary" onclick={() => openUrl(REPO)}><Icon name="globe" size={15} /> {tr('Source code')}</button>
      <button onclick={onlicences}><Icon name="file" size={15} /> {tr('Licences')}</button>
    </div>
  </section>

  <section class="update" class:fresh={updates.step === 'found' || updates.step === 'ready'} aria-label={tr('Updates')} aria-live="polite">
    <div class="state">
      <span class="badge">
        {#if updates.step === 'checking' || updates.step === 'installing'}<span class="spinner"></span>
        {:else if updates.step === 'found' || updates.step === 'ready'}<Icon name="sparkle" size={18} />
        {:else if updates.step === 'failed'}<Icon name="info" size={18} />
        {:else if updates.step === 'newest'}<Icon name="check" size={18} />{:else}<Icon name="sparkle" size={18} />{/if}
      </span>
      <div class="what">
        {#if updates.step === 'checking'}
          <strong>{tr('Looking for a new version…')}</strong>
        {:else if updates.step === 'found' && updates.found}
          <strong>{tr('Biblion {version} is out', { version: updates.found.version })}</strong>
          <span>
            {updates.found.date ? tr('Released on {date}. You have {current}.', { date: dateOf(updates.found.date), current: updates.found.current }) : tr('You have {current}.', { current: updates.found.current })}
            {#if updates.how === 'manual'}{tr('This copy cannot update itself: download the new version from its page.')}{/if}
          </span>
        {:else if updates.step === 'installing'}
          <strong>{updates.progress === null ? tr('Downloading the new version…') : tr('Downloading the new version… {percent}%', { percent: Math.floor(updates.progress * 100) })}</strong>
          <span class="bar"><span style:width={`${(updates.progress ?? 0.5) * 100}%`} class:unknown={updates.progress === null}></span></span>
        {:else if updates.step === 'ready'}
          <strong>{tr('The new version is installed')}</strong>
          <span>{tr('Open Biblion again to start using it.')}</span>
        {:else if updates.step === 'failed'}
          <strong>{tr('Something went wrong')}</strong>
          <span>{updates.error}</span>
        {:else if updates.step === 'newest'}
          <strong>{tr('You have the newest version')}</strong>
          <span>{tr('Biblion {version} is the latest.', { version })}</span>
        {:else}
          <strong>{tr('Updates')}</strong>
          <span>{tr('New versions install from here, without downloading Biblion again.')}</span>
        {/if}
      </div>
      <div class="actions">
        {#if updates.step === 'found' && updates.how !== 'manual'}
          <button class="primary" onclick={() => updates.install()}>{tr('Update now')}</button>
          <button class="ghost" onclick={() => openUrl(RELEASES)}>{tr('Release page')}</button>
        {:else if updates.step === 'found'}
          <button class="primary" onclick={() => openUrl(RELEASES)}>{tr('Open the download page')}</button>
        {:else if updates.step === 'ready'}
          <button class="primary" onclick={() => updates.restart()}>{tr('Open again now')}</button>
        {:else if updates.step !== 'installing'}
          <button onclick={() => updates.check()} disabled={updates.step === 'checking'}>{updates.step === 'failed' ? tr('Try again') : tr('Look for updates')}</button>
        {/if}
      </div>
    </div>
    {#if (updates.step === 'found' || updates.step === 'installing') && updates.brings.length}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <div class="brings" class:all={broughtAll || !broughtTall} bind:this={bringsBox} role="region" aria-label={tr('What Biblion {version} brings', { version: updates.found?.version ?? '' })} onclick={follow}>
        <h5>{tr('What Biblion {version} brings', { version: updates.found?.version ?? '' })}</h5>
        {#each updates.brings as r (r.version)}
          {#if updates.brings.length > 1}<p class="brings-version">{tr('Version {version}', { version: r.version })}</p>{/if}
          <ReleaseNotes release={r} />
        {/each}
      </div>
      {#if broughtTall}<button class="ghost more" onclick={() => (broughtAll = !broughtAll)}>{broughtAll ? tr('Show less') : tr('Show everything')}</button>{/if}
    {/if}
    <Switch
      label={tr('Look for new versions when Biblion opens')}
      description={tr('Only asks GitHub which version is the newest, and tells you; nothing is installed until you choose it.')}
      checked={updates.auto}
      onchange={(v) => updates.setAuto(v).catch(() => {})}
    />
  </section>

  <ul class="promises">
    {#each PROMISES as p (p.title)}
      <li>
        <span class="chip"><Icon name={p.icon} size={17} /></span>
        <strong>{tr(p.title)}</strong>
        <span>{tr(p.text)}</span>
      </li>
    {/each}
  </ul>

  <h4>{tr('What’s new')}</h4>
  <div class="news">
    <div class="versions" role="tablist" aria-label={tr('Versions')}>
      {#each releases as r (r.version)}
        <button role="tab" aria-selected={shown === r.version} class:on={shown === r.version} onclick={() => (open = r.version)}>
          <strong>{r.version === 'Next' ? tr('On the way') : r.version}</strong>
          <span>
            {#if r.version === version}{tr('Installed')}{:else if r.date}{when(r.date)}{:else}{tr('Not released yet')}{/if}
          </span>
        </button>
      {/each}
    </div>
    {#each releases.filter((r) => r.version === shown) as r (r.version)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="notes" role="tabpanel" tabindex="0" onclick={follow}>
        <header>
          <h5>{r.version === 'Next' ? tr('On the way') : tr('Version {version}', { version: r.version })}</h5>
          {#if r.date}<span>{when(r.date)}</span>{:else}<span>{tr('Already in this copy, coming in the next version.')}</span>{/if}
        </header>
        <ReleaseNotes release={r} />
      </div>
    {/each}
  </div>

  <h4>{tr('Help Biblion grow')}</h4>
  <div class="help">
    {#each HELP as h (h.title)}
      <button onclick={() => openUrl(h.url)}>
        <span class="chip"><Icon name={h.icon} size={17} /></span>
        <strong>{tr(h.title)}</strong>
        <span>{tr(h.text)}</span>
      </button>
    {/each}
  </div>

  <div class="report">
    <div class="report-head">
      <span>{tr('Details for a report')}</span>
      <button onclick={copy}><Icon name={copied ? 'check' : 'copy'} size={14} /> {copied ? tr('Copied') : tr('Copy')}</button>
    </div>
    <pre>{details}</pre>
  </div>

  <h4>{tr('Made with')}</h4>
  <ul class="made">
    {#each CREDITS as c (c.name)}
      <li>
        <button onclick={() => openUrl(c.url)}>
          <strong>{c.name}</strong>
          <span>{tr(c.what)}</span>
        </button>
      </li>
    {/each}
  </ul>

  <p class="rights">{tr('Made by Crystal. © 2026, free software under the GNU GPL 3.0 or later.')}</p>
</div>

<style>
  .about {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .hero {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 22px;
    padding: 24px;
    border: 1px solid var(--border);
    border-radius: 22px;
    background:
      radial-gradient(90% 160% at 0% 0%, color-mix(in srgb, var(--accent) 20%, transparent), transparent 60%),
      var(--surface);
  }

  .update {
    padding: 6px 18px 4px;
    border: 1px solid var(--border);
    border-radius: 18px;
    background: var(--surface);
    transition: border-color 0.3s, box-shadow 0.3s;
  }

  .brings {
    position: relative;
    max-height: 220px;
    overflow: hidden;
    margin: 4px 0 8px;
    padding: 16px 20px 6px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--accent) 6%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 22%, var(--border));
  }

  .brings::after {
    content: '';
    position: absolute;
    inset: auto 0 0;
    height: 56px;
    background: linear-gradient(transparent, color-mix(in srgb, var(--accent) 6%, var(--surface)));
    pointer-events: none;
  }

  .brings.all {
    max-height: none;
  }

  .brings.all::after {
    display: none;
  }

  .brings h5 {
    margin: 0 0 6px;
    font-size: 17px;
  }

  .brings-version {
    margin: 14px 0 0;
    font-weight: 650;
    font-size: 13px;
  }

  .more {
    margin-bottom: 8px;
  }

  .update.fresh {
    border-color: color-mix(in srgb, var(--accent) 55%, var(--border));
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .state {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 14px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
  }

  .badge {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 12px;
    background: var(--surface-2);
    color: var(--muted);
  }

  .fresh .badge {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .what {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .what span {
    color: var(--muted);
    font-size: 13px;
    line-height: 1.45;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: end;
    gap: 8px;
  }

  .bar {
    display: block;
    height: 6px;
    margin-top: 6px;
    overflow: hidden;
    border-radius: 99px;
    background: var(--surface-2);
  }

  .bar span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.25s;
  }

  .bar span.unknown {
    animation: slide 1.2s ease-in-out infinite alternate;
  }

  @keyframes slide {
    from { transform: translateX(-60%); }
    to { transform: translateX(160%); }
  }

  .spinner {
    width: 16px;
    height: 16px;
    border: 2px solid color-mix(in srgb, var(--accent) 30%, transparent);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  @media (prefers-reduced-motion: reduce) {
    .spinner,
    .bar span.unknown {
      animation: none;
    }
  }

  @media (max-width: 720px) {
    .state {
      grid-template-columns: auto minmax(0, 1fr);
    }
    .actions {
      grid-column: 1 / -1;
      justify-content: start;
    }
  }

  .logo {
    width: 76px;
    height: 76px;
    filter: drop-shadow(0 10px 22px color-mix(in srgb, var(--accent) 35%, transparent));
  }

  h3 {
    margin: 0;
    font-family: var(--serif);
    font-size: 32px;
    font-weight: 600;
    line-height: 1.1;
  }

  .who p {
    max-width: 52ch;
    margin: 6px 0 10px;
    color: var(--muted);
    line-height: 1.5;
  }

  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .tag {
    padding: 3px 10px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--muted);
    font-size: 12px;
  }

  .tag.strong {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 650;
  }

  .links {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }

  .primary {
    border-color: transparent;
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
  }

  .chip {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--accent-soft);
    color: var(--accent);
  }

  .promises {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .promises li,
  .help button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--surface);
    text-align: left;
  }

  .promises strong,
  .help strong {
    margin-top: 4px;
    font-size: 14px;
    font-weight: 650;
  }

  .promises span:last-child,
  .help span:last-child {
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--muted);
  }

  h4 {
    margin: 18px 0 0;
    font-size: 16px;
    font-weight: 650;
  }

  /* ── What's new ── */
  .news {
    display: grid;
    grid-template-columns: 180px minmax(0, 1fr);
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 18px;
    background: var(--surface);
  }

  .versions {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px;
    border-right: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface-2) 40%, transparent);
  }

  .versions button {
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    padding: 9px 12px;
    border: none;
    border-radius: 11px;
    background: none;
    color: var(--text);
    text-align: left;
  }

  .versions button:hover {
    background: var(--surface-2);
  }

  .versions button.on {
    background: var(--accent-soft);
  }

  .versions strong {
    font-size: 14px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }

  .versions .on strong {
    color: var(--accent);
  }

  .versions span {
    font-size: 11.5px;
    color: var(--muted);
  }

  .notes {
    max-height: 460px;
    overflow-y: auto;
    padding: 20px 24px 22px;
  }

  .notes header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 4px 14px;
    margin-bottom: 8px;
  }

  h5 {
    margin: 0;
    font-family: var(--serif);
    font-size: 21px;
    font-weight: 600;
  }

  .notes header span {
    font-size: 12.5px;
    color: var(--muted);
  }

  /* ── Help ── */
  .help {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }

  .help button {
    justify-content: flex-start;
    color: var(--text);
    font-weight: inherit;
  }

  .help button:hover {
    border-color: var(--accent);
  }

  .report {
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--surface);
  }

  .report-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px 10px 16px;
    border-bottom: 1px solid var(--border);
    font-size: 13px;
    font-weight: 600;
  }

  .report-head button {
    padding: 5px 11px;
    font-size: 12.5px;
  }

  pre {
    margin: 0;
    padding: 14px 16px;
    overflow-x: auto;
    color: var(--muted);
    font-size: 12.5px;
    line-height: 1.6;
    white-space: pre-wrap;
    word-break: break-all;
  }

  /* ── Made with ── */
  .made {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .made button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    width: 100%;
    height: 100%;
    padding: 11px 14px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: none;
    color: var(--text);
    text-align: left;
  }

  .made button:hover {
    border-color: var(--accent);
  }

  .made strong {
    font-size: 13px;
    font-weight: 650;
  }

  .made span {
    font-size: 12px;
    color: var(--muted);
  }

  .rights {
    margin: 10px 0 0;
    font-size: 12px;
    color: var(--muted);
  }

  @media (max-width: 900px) {
    .hero {
      grid-template-columns: auto minmax(0, 1fr);
    }

    .links {
      grid-column: 1 / -1;
      flex-direction: row;
    }

    .promises,
    .help {
      grid-template-columns: 1fr;
    }

    .news {
      grid-template-columns: 1fr;
    }

    .versions {
      flex-direction: row;
      overflow-x: auto;
      border-right: none;
      border-bottom: 1px solid var(--border);
    }
  }
</style>
