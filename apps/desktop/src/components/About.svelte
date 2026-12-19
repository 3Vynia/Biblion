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
  import { inline, parseChangelog } from '../lib/changelog'
  import { i18n, msg, tr } from '../lib/i18n.svelte'

  let { onlicences }: { onlicences: () => void } = $props()

  const REPO = 'https://github.com/3Vynia/Biblion'

  const releases = $derived(parseChangelog(i18n.locale.startsWith('es') ? es : en))
  // The newest first: what is on its way, if this copy has it.
  let open = $state<string | null>(null)
  const shown = $derived(open ?? releases[0]?.version)

  const SECTION_NAMES: Record<string, string> = {
    New: msg('New||changes'),
    Library: msg('Library'),
    Reading: msg('Reading'),
    'Read aloud': msg('Read aloud'),
    Discover: msg('Discover'),
    Ambience: msg('Ambience'),
    Stats: msg('Stats'),
    'And also': msg('And also'),
    Better: msg('Better'),
    Fixed: msg('Fixed'),
    Privacy: msg('Privacy'),
    'Good to know': msg('Good to know'),
  }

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
        {#each r.intro as p, i (i)}<p class="intro">{@html inline(p)}</p>{/each}
        {#each r.sections as s (s.title)}
          <h6>{SECTION_NAMES[s.title] ? tr(SECTION_NAMES[s.title]) : s.title}</h6>
          {#each s.text as p, i (i)}<p>{@html inline(p)}</p>{/each}
          {#if s.items.length}
            <ul class="items">
              {#each s.items as item, i (i)}<li>{@html inline(item)}</li>{/each}
            </ul>
          {/if}
        {/each}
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

  <p class="rights">{tr('Made by Crystal. © 2026, all rights reserved.')}</p>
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

  h6 {
    margin: 18px 0 8px;
    color: var(--accent);
    font-size: 13px;
    font-weight: 650;
  }

  .notes p {
    margin: 0 0 8px;
    font-size: 13.5px;
    line-height: 1.6;
  }

  .intro {
    color: var(--muted);
  }

  .items {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .items li {
    position: relative;
    padding-left: 18px;
    font-size: 13.5px;
    line-height: 1.6;
  }

  .items li::before {
    content: '';
    position: absolute;
    left: 3px;
    top: 0.62em;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--accent) 70%, transparent);
  }

  .notes :global(kbd) {
    padding: 1px 6px;
    border: 1px solid var(--border);
    border-bottom-width: 2px;
    border-radius: 5px;
    font-family: inherit;
    font-size: 12px;
  }

  .notes :global(code) {
    padding: 1px 5px;
    border-radius: 5px;
    background: var(--surface-2);
    font-size: 12.5px;
  }

  .notes :global(a) {
    color: var(--accent);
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
