<script module lang="ts">
  import { version } from '../../package.json'
  import type { SettingsPanelId } from '../lib/nav.svelte'

  /** Settings opens where it was left. */
  let last: SettingsPanelId = 'appearance'
</script>

<script lang="ts">
  import { folders, SERVICES } from '../lib/folders.svelte'
  import Select from '../components/Select.svelte'
  import { formatList, formatNumber, LANGUAGES, msg, tr, trn } from '../lib/i18n.svelte'
  import { onMount, untrack } from 'svelte'
  import { open } from '@tauri-apps/plugin-dialog'
  import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
  import { confirm } from '../lib/dialog.svelte'
  import { dictionaries } from '../lib/dictionaries.svelte'
  import { markupToText } from '../lib/dictionary'
  import AudioArt from '../components/AudioArt.svelte'
  import { AUDIO_RATIO, type AudioLook } from '../lib/audioArt'
  import Downloaded from '../components/Downloaded.svelte'
  import DictionaryStore from '../components/DictionaryStore.svelte'
  import VoicePanel from '../reader/VoicePanel.svelte'
  import About from '../components/About.svelte'
  import { engineOf } from '../lib/narrator/catalog'
  import { STYLES } from '../lib/narrator/settings'
  import { voices } from '../lib/narrator/voices.svelte'
  import type { AutoBackup, BiblionFolder, DictionaryInfo, FolderInfo } from '../lib/types'
  import { backUpNow, describe, exportNotes, pickBackupFile, restoreFrom } from '../lib/backup'
  import { sceneName } from '../lib/ambience/settings'
  import { ambience } from '../lib/ambience/store.svelte'
  import Icon, { type IconName } from '../components/Icon.svelte'
  import Switch from '../components/Switch.svelte'
  import SettingRow from '../components/SettingRow.svelte'
  import AmbiencePanel from '../components/AmbiencePanel.svelte'
  import GestureSettings from '../components/GestureSettings.svelte'
  import ShortcutList from '../components/ShortcutList.svelte'
  import { FONTS, themeOf } from '../reader/readerSettings'
  import ReadingSettings from '../reader/ReadingSettings.svelte'
  import { catalogs } from '../lib/catalogs.svelte'
  import { manga } from '../lib/manga.svelte'
  import { readerSettings } from '../reader/settingsStore.svelte'
  import { api, errorMessage } from '../lib/api'
  import { formatBytes, formatCount, formatDate, formatDuration } from '../lib/format'
  import { library } from '../lib/library.svelte'
  import { nav } from '../lib/nav.svelte'
  import { free, SOURCES } from '../lib/free.svelte'
  import { onlineAuthors, onlineComics, onlineMetadata } from '../lib/onlineMetadata.svelte'
  import { rise } from '../lib/motion'
  import { scan } from '../lib/scan.svelte'
  import { ACCENTS, ui, type AccentId, type CoverSize, type Effects, type ThemeMode } from '../lib/uiSettings.svelte'
  import { updates } from '../lib/updates.svelte'

  interface Props {
    roots: string[]
    onrootschange: (roots: string[]) => void
  }

  let { roots, onrootschange }: Props = $props()

  interface Section {
    id: SettingsPanelId
    label: string
    icon: IconName
    /** Extra words the search box should find this section by. */
    keywords: string
  }

  /** The entries of the index; those with several parts show them as tabs. */
  const ENTRIES: Section[][] = [
    [
      { id: 'appearance', label: msg('Appearance'), icon: 'sparkle', keywords: msg('language english translation theme dark light system accent colour color cover size titles captions audiobooks cd disc cassette animations motion sidebar compact') },
      { id: 'ambience', label: msg('Ambience'), icon: 'sound', keywords: msg('sound soundscape rain fireplace sea scenes music folder songs shuffle sleep timer page turn volume') },
    ],
    [
      { id: 'library', label: msg('Library'), icon: 'folder', keywords: msg('folders audiobooks audio listen mp3 m4b scan rescan watch startup new books health duplicates') },
      { id: 'backup', label: msg('Backup'), icon: 'save', keywords: msg('restore export notes markdown automatic copy highlights progress data folder') },
    ],
    [
      { id: 'reading', label: msg('Reading'), icon: 'reading', keywords: msg('font size line spacing margins justify hyphenation theme day sepia night console preview comics manga strip direction pdf djvu scans brightness audiobooks speed yearly goal') },
      { id: 'voice', label: msg('Read aloud'), icon: 'headphones', keywords: msg('voice voices listen speak tts text to speech narrator speed mystery download languages') },
      { id: 'dictionaries', label: msg('Dictionaries'), icon: 'define', keywords: msg('define word stardict freedict lookup download languages') },
    ],
    [
      { id: 'privacy', label: msg('Online services'), icon: 'globe', keywords: msg('internet network wiktionary online offline open library anilist manga manhwa metadata covers details free gutenberg librivox download') },
    ],
    [
      { id: 'gestures', label: msg('Touchpad & mouse'), icon: 'touchpad', keywords: msg('touchpad trackpad mouse gestures swipe slide two fingers pinch zoom wheel scroll side buttons back forward turn page click edges') },
    ],
    [
      { id: 'keyboard', label: msg('Keyboard'), icon: 'keyboard', keywords: msg('shortcuts keys hotkeys') },
    ],
    [
      { id: 'about', label: msg('About'), icon: 'info', keywords: msg('version licences licenses open source credits') },
    ],
  ]
  const SECTIONS = ENTRIES.flat()

  let scroller = $state<HTMLDivElement>()
  let current = $state<SettingsPanelId>(last)
  let query = $state('')
  let folderError = $state<string | null>(null)
  let audioRoots = $state<string[]>([])
  let audioError = $state<string | null>(null)
  let dataDir = $state('')
  let copied = $state(false)
  let licences = $state(false)
  let dictError = $state<string | null>(null)
  let installing = $state(false)
  /** The dictionary whose credits are open. */
  let credits = $state<string | null>(null)

  const terms = $derived(query.trim().toLowerCase().split(/\s+/).filter(Boolean))
  const matches = (s: Section) => terms.every((t) => `${tr(s.label)} ${tr(s.keywords)} ${s.label} ${s.keywords}`.toLowerCase().includes(t))
  const shown = $derived(new Set(SECTIONS.filter(matches).map((s) => s.id)))
  /** One panel at a time; a search shows every panel that matches. */
  const visible = (id: SettingsPanelId) => (terms.length ? shown.has(id) : current === id)

  const entry = $derived(ENTRIES.find((e) => e.some((s) => s.id === current))!)

  function show(id: SettingsPanelId) {
    query = ''
    current = last = id
    scroller?.scrollTo({ top: 0, behavior: 'instant' })
  }

  // A link to a panel works even when Settings is already open.
  $effect(() => {
    void nav.moves
    const route = nav.route
    if (route.name === 'settings' && route.panel) untrack(() => show(route.panel!))
  })

  async function addDictionary() {
    dictError = null
    const picked = await open({
      multiple: false,
      title: tr('Choose a StarDict dictionary'),
      filters: [{ name: tr('StarDict dictionary'), extensions: ['ifo', 'zip', 'gz', 'tgz', 'xz', 'txz', 'zst', 'tar'] }],
    })
    if (typeof picked !== 'string') return
    installing = true
    try {
      dictionaries.installed = await api.installDictionary(picked)
    } catch (e) {
      dictError = errorMessage(e)
    } finally {
      installing = false
    }
  }

  async function removeEngine() {
    const ok = await confirm({
      title: tr('Remove the manga engine?'),
      message: tr('The engine and the sources you added are deleted from Biblion’s data folder. Chapters already in your library stay.'),
      confirmLabel: tr('Remove engine'),
      danger: true,
    })
    if (ok) await manga.remove().catch(() => {})
  }

  async function removeDictionary(d: DictionaryInfo) {
    const ok = await confirm({
      title: tr('Remove “{name}”?', { name: d.name }),
      message: tr("Its files are deleted from Biblion's data folder. You can add it again later."),
      confirmLabel: tr('Remove dictionary'),
      danger: true,
    })
    if (!ok) return
    try {
      dictionaries.installed = await api.removeDictionary(d.id)
    } catch (e) {
      dictError = errorMessage(e)
    }
  }

  // ── Backup ──
  let backupBusy = $state<string | null>(null)
  let backupMessage = $state<string | null>(null)
  let backupError = $state<string | null>(null)
  let restorePrefs = $state(false)
  let autoBackup = $state(true)
  let autoBackups = $state<AutoBackup[]>([])

  async function backupAction(label: string, fn: () => Promise<string | null>) {
    backupBusy = label
    backupError = null
    try {
      const message = await fn()
      if (message) backupMessage = message
    } catch (e) {
      backupError = errorMessage(e)
    } finally {
      backupBusy = null
    }
  }

  const saveBackup = () =>
    backupAction('save', async () => {
      const b = await backUpNow()
      if (!b) return null
      return tr('Saved ({size}). {list}.', {
        size: formatBytes(b.size),
        list: formatList([
          trn(b.annotations, '{n} highlight or note', '{n} highlights and notes'),
          trn(b.progress, 'progress of {n} book', 'progress of {n} books'),
          trn(b.shelves, '{n} collection', '{n} collections'),
        ]),
      })
    })

  const restoreBackup = (path: string | null) =>
    backupAction('restore', async () => {
      const file = path ?? (await pickBackupFile())
      if (!file) return null
      const report = await restoreFrom(file, restorePrefs)
      if (!report) return null
      library.changed()
      if (restorePrefs) await Promise.all([ui.reload(), readerSettings.reload(), ambience.reload()])
      const changes = describe(report)
      return changes.length ? tr('Restored: {changes}.', { changes: changes.join(', ') }) : tr('Nothing to restore: your library already had everything.')
    })

  const exportAllNotes = () =>
    backupAction('notes', async () => {
      const done = await exportNotes()
      return done ? tr('Exported: {notes}, {books}.', { notes: trn(done.notes, '{n} note', '{n} notes'), books: trn(done.books, '{n} book', '{n} books') }) : null
    })

  async function setAutoBackup(on: boolean) {
    autoBackup = on
    try {
      await api.setAutoBackup(on)
    } catch (e) {
      autoBackup = !on
      backupError = errorMessage(e)
    }
  }

  async function showBackupsFolder() {
    try {
      const first = autoBackups[0]
      await revealItemInDir(first ? first.path : await api.backupsDir())
    } catch (e) {
      backupError = errorMessage(e)
    }
  }

  let watchFolders = $state(true)
  async function setWatch(on: boolean) {
    watchFolders = on
    try {
      await api.setWatchFolders(on)
    } catch (e) {
      watchFolders = !on
      folderError = errorMessage(e)
    }
  }

  onMount(() => {
    readerSettings.load()
    api.getWatchFolders().then((v) => (watchFolders = v)).catch(() => {})
    api.getAutoBackup().then((v) => (autoBackup = v)).catch(() => {})
    api.listAutoBackups().then((v) => (autoBackups = v)).catch(() => {})
    api.getAudioRoots().then((v) => (audioRoots = v)).catch(() => {})
    folders.load().catch(() => {})
    api.biblionFolder().then((b) => (home = b)).catch(() => {})
    api.dataDir().then((d) => (dataDir = d)).catch(() => {})
    dictionaries.load()
    voices.load()
    void catalogs.load()
    manga.load().catch(() => {})
    onlineMetadata.load()
    onlineAuthors.load()
    onlineComics.load()
    free.load()
  })

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && query) {
      e.stopPropagation()
      query = ''
    } else if (e.key === 'Enter') {
      const first = SECTIONS.find((s) => shown.has(s.id))
      if (first) show(first.id)
    }
  }

  async function addFolder() {
    folderError = null
    const picked = await open({ directory: true, multiple: false, title: tr('Choose a folder with books') })
    if (typeof picked !== 'string') return
    try {
      onrootschange(await api.addRoot(picked))
      scan.start()
    } catch (e) {
      folderError = errorMessage(e)
    }
  }

  async function removeFolder(path: string) {
    folderError = null
    const ok = await confirm({
      title: tr('Stop using this folder?'),
      message: tr('Biblion stops looking for books in {path}. The files themselves are not touched, and you can add the folder again later.', { path }),
      confirmLabel: tr('Remove folder'),
      danger: true,
    })
    if (!ok) return
    try {
      onrootschange(await api.removeRoot(path))
    } catch (e) {
      folderError = errorMessage(e)
    }
  }

  let folderServiceError = $state<string | null>(null)

  /** Changing a service's folder: asked first, nothing already there moves. */
  let home = $state<BiblionFolder | null>(null)
  let moving = $state(false)
  let movedNote = $state<string | null>(null)

  const isInside = (path: string, folder: string) => path === folder || path.startsWith(folder.endsWith('/') || folder.endsWith('\\') ? folder : folder + (folder.includes('\\') ? '\\' : '/'))

  function reveal(path: string) {
    api.openFolder(path).catch((e) => (folderServiceError = errorMessage(e)))
  }

  async function chooseDownloadFolder(f: FolderInfo, path?: string) {
    folderServiceError = null
    movedNote = null
    const name = tr(SERVICES[f.service].name)
    const picked = path ?? (await open({ directory: true, multiple: false, title: tr('Where should {service} go?', { service: name }) }))
    if (typeof picked !== 'string' || picked === f.folder) return
    const plan = f.folder ? await api.downloadFolderPlan(f.service).catch(() => ({ count: 0, bytes: 0 })) : { count: 0, bytes: 0 }
    let bring = plan.count > 0
    const ok = await confirm({
      title: tr('Change where {service} goes?', { service: name }),
      message: tr('New downloads go to the new folder. Your own files in the old one are never moved.'),
      confirmLabel: tr('Change folder'),
      paths: { from: f.folder, to: picked },
      option: plan.count
        ? {
            label: trn(plan.count, 'Move the {n} download Biblion made there', 'Move the {n} downloads Biblion made there'),
            hint: tr('{size}. Reading progress and notes stay with them. If you leave them, they stay in your library where they are.', { size: formatBytes(plan.bytes) }),
            checked: true,
            onchange: (v) => (bring = v),
          }
        : undefined,
    })
    if (!ok) return
    moving = bring
    try {
      const moved = await api.changeDownloadFolder(f.service, picked, bring)
      await folders.load()
      folders.rootsChanged++
      audioRoots = await api.getAudioRoots()
      if (bring) movedNote = moved.kept ? tr('{n} moved; {kept} stayed, because the new folder already had files with those names.', { n: moved.moved, kept: moved.kept }) : trn(moved.moved, '{n} download moved.', '{n} downloads moved.')
    } catch (e) {
      folderServiceError = errorMessage(e)
    } finally {
      moving = false
    }
  }

  async function changeBiblionFolder() {
    if (!home) return
    folderServiceError = null
    const picked = await open({ directory: true, multiple: false, title: tr('Where should the Biblion folder be?') })
    if (typeof picked !== 'string') return
    const sep = picked.includes('\\') ? '\\' : '/'
    const to = /[\\/]biblion$/i.test(picked) ? picked : `${picked}${sep}Biblion`
    if (to === home.folder) return
    let bring = true
    const ok = await confirm({
      title: tr('Move the Biblion folder?'),
      message: tr('Biblion starts again, and its data moves to the new folder before it opens. Your own library folders stay where they are.'),
      confirmLabel: tr('Move and start again'),
      paths: { from: home.folder, to },
      option: home.folder
        ? { label: tr('Bring what Biblion downloaded too'), hint: tr('Books, audiobooks and manga in the Biblion folder follow it.'), checked: true, onchange: (v) => (bring = v) }
        : undefined,
    })
    if (!ok) return
    moving = true
    try {
      await api.chooseBiblionFolder(to, bring)
    } catch (e) {
      folderServiceError = errorMessage(e)
      moving = false
    }
  }

  async function addAudioFolder() {
    audioError = null
    const picked = await open({ directory: true, multiple: false, title: tr('Choose a folder with audiobooks') })
    if (typeof picked !== 'string') return
    try {
      audioRoots = await api.addAudioRoot(picked)
      scan.start()
    } catch (e) {
      audioError = errorMessage(e)
    }
  }

  type Kind = 'books' | 'audio' | 'both'
  const KIND_OPTIONS: { value: Kind; label: string }[] = [
    { value: 'books', label: msg('Books') },
    { value: 'audio', label: msg('Audiobooks') },
    { value: 'both', label: msg('Books and audiobooks') },
  ]
  /** Book and audiobook folders, as one list. */
  const libraryFolders = $derived.by(() => {
    const all = new Map<string, { path: string; books: boolean; audio: boolean }>()
    for (const p of roots) all.set(p, { path: p, books: true, audio: false })
    for (const p of audioRoots) all.set(p, { path: p, books: all.get(p)?.books ?? false, audio: true })
    return [...all.values()]
  })
  const kindOf = (f: { books: boolean; audio: boolean }): Kind => (f.books && f.audio ? 'both' : f.audio ? 'audio' : 'books')
  const isBiblions = (path: string) => !!home?.folder && isInside(path, home.folder)

  /** Changing what a folder holds: what it stops being is asked first. */
  async function setKind(f: { path: string; books: boolean; audio: boolean }, kind: Kind) {
    const books = kind !== 'audio'
    const audio = kind !== 'books'
    const losing = (f.books && !books) || (f.audio && !audio)
    if (losing) {
      const ok = await confirm({
        title: tr('Change what this folder holds?'),
        message: f.books && !books
          ? tr('Biblion stops looking for books in {path}. The files themselves are not touched.', { path: f.path })
          : tr('Biblion stops looking for audiobooks in {path}. The files themselves are not touched.', { path: f.path }),
        confirmLabel: tr('Change'),
      })
      if (!ok) return
    }
    folderError = null
    try {
      if (books && !f.books) onrootschange(await api.addRoot(f.path))
      if (audio && !f.audio) audioRoots = await api.addAudioRoot(f.path)
      if (!books && f.books) onrootschange(await api.removeRoot(f.path))
      if (!audio && f.audio) audioRoots = await api.removeAudioRoot(f.path)
      if (!losing) scan.start()
    } catch (e) {
      folderError = errorMessage(e)
    }
  }

  async function removeLibraryFolder(f: { path: string; books: boolean; audio: boolean }) {
    if (f.books && !f.audio) return removeFolder(f.path)
    if (f.audio && !f.books) return removeAudioFolder(f.path)
    const ok = await confirm({
      title: tr('Stop using this folder?'),
      message: tr('Biblion stops looking for books in {path}. The files themselves are not touched, and you can add the folder again later.', { path: f.path }),
      confirmLabel: tr('Remove folder'),
      danger: true,
    })
    if (!ok) return
    try {
      onrootschange(await api.removeRoot(f.path))
      audioRoots = await api.removeAudioRoot(f.path)
    } catch (e) {
      folderError = errorMessage(e)
    }
  }

  async function removeAudioFolder(path: string) {
    audioError = null
    const ok = await confirm({
      title: tr('Stop using this folder?'),
      message: tr('Biblion stops looking for audiobooks in {path}. The files themselves are not touched, and you can add the folder again later.', { path }),
      confirmLabel: tr('Remove folder'),
      danger: true,
    })
    if (!ok) return
    try {
      audioRoots = await api.removeAudioRoot(path)
    } catch (e) {
      audioError = errorMessage(e)
    }
  }

  async function copyDataDir() {
    await navigator.clipboard?.writeText(dataDir).catch(() => {})
    copied = true
    setTimeout(() => (copied = false), 1400)
  }

  const THEME_OPTIONS: { id: ThemeMode; label: string }[] = [
    { id: 'system', label: msg('System') },
    { id: 'light', label: msg('Light') },
    { id: 'dark', label: msg('Dark') },
  ]
  const LOOKS: { id: AudioLook; label: string }[] = [
    { id: 'disc', label: msg('CD') },
    { id: 'cassette', label: msg('Cassette') },
    { id: 'classic', label: msg('Classic') },
  ]
  const EFFECTS: { id: Effects; label: string; note: string }[] = [
    { id: 'none', label: msg('None'), note: msg('Everything still. The lightest.') },
    { id: 'subtle', label: msg('Subtle'), note: msg('Soft entrances, covers that lift.') },
    { id: 'full', label: msg('Full'), note: msg('Also light, glow and covers that tilt.') },
  ]
  const SIZES: { id: CoverSize; label: string; w: number }[] = [
    { id: 'small', label: msg('Small'), w: 10 },
    { id: 'medium', label: msg('Medium'), w: 13 },
    { id: 'large', label: msg('Large'), w: 16 },
  ]

  const lastScan = $derived(
    scan.report && !scan.running
      ? [
          trn(scan.report.found, '{n} book in {time}.', '{n} books in {time}.', { time: formatDuration(scan.report.elapsed_ms) }),
          tr('New: {added}.', { added: formatCount(scan.report.added) }),
          scan.report.errors ? tr('Could not be read fully: {errors}.', { errors: formatCount(scan.report.errors) }) : '',
          ].join(' ')
      : tr('Find books added, moved or deleted in your folders.'),
  )

  const r = $derived(readerSettings.value)

  function privacySummary(words: boolean, books: boolean, sources: string[]) {
    if (sources.length) return tr('Can go online for {list}', { list: [...(words ? [tr('single words')] : []), ...(books ? [tr('book details')] : []), ...sources].join(', ') })
    if (words && books) return tr('Single words go to Wiktionary, book searches to Open Library and AniList')
    if (words) return tr('Only single words go online, to Wiktionary')
    if (books) return tr('Only the book searches you make go online, to Open Library and AniList')
    return tr('Nothing leaves this computer')
  }

  // One line under each heading: what this section is set to right now.
  const summary = $derived<Record<string, string>>({
    appearance: [
      tr('{theme} theme', { theme: tr(THEME_OPTIONS.find((t) => t.id === ui.value.theme)?.label ?? '') }),
      tr('{color} accent', { color: tr(ACCENTS[ui.value.accent].label).toLowerCase() }),
      tr({ small: msg('small covers'), medium: msg('medium covers'), large: msg('large covers') }[ui.value.coverSize]),
    ].join(' · '),
    library: [
      trn(roots.length, '{n} folder', '{n} folders'),
      library.stats ? trn(library.stats.books, '{n} book', '{n} books') : null,
      watchFolders ? tr('watching on') : tr('watching off'),
    ]
      .filter(Boolean)
      .join(' · '),
    reading: `${tr(themeOf(r.theme, r).label)} · ${tr('{font} font', { font: tr(FONTS[r.font].label) })} · ${tr('{percent}% text', { percent: r.fontSize })}`,
    voice: voices.some ? tr('{voice} · {style}', { voice: engineOf(ui.value.voice.engine).name, style: tr(STYLES[ui.value.voice.style].label) }) : tr('Voices not downloaded'),
    dictionaries: `${tr('{n} offline', { n: dictionaries.installed.length })} · ${ui.value.onlineWords ? tr('online lookups on') : tr('online lookups off')}`,
    ambience: ambience.playing ? tr('Playing · {name}', { name: ambience.active ? sceneName(ambience.active) : tr('your mix') }) : tr('Not playing'),
    backup: autoBackup
      ? autoBackups[0]
        ? tr('Automatic backups on · last {date}', { date: formatDate(autoBackups[0].created_at) })
        : tr('Automatic backups on')
      : tr('Automatic backups off'),
    privacy: privacySummary(ui.value.onlineWords, onlineMetadata.enabled, [...(onlineMetadata.enabled && onlineComics.enabled ? ['Grand Comics Database'] : []), ...(dictionaries.enabled ? [tr('dictionaries')] : []), ...(voices.enabled ? [tr('voices')] : []), ...(catalogs.enabled ? [tr('your catalogs')] : []), ...(manga.enabled ? [tr('manga')] : []), ...(onlineAuthors.enabled ? ['Wikipedia'] : []), ...SOURCES.filter((s) => free.on.includes(s.id)).map((s) => s.name)]),
    gestures: tr('Two fingers, the wheel, pinching and the side buttons'),
    keyboard: tr('Press ? anywhere to see them'),
    about: `Biblion ${version}`,
  })
</script>

<div class="room">
<div class="settings">
  <nav class="index" aria-label={tr('Settings sections')} in:rise={{ y: 6 }}>
    <h1>{tr('Settings')}</h1>
    <label class="find">
      <Icon name="search" size={15} />
      <input
        id="settings-search"
        data-view-search
        type="search"
        placeholder={tr('Search settings')}
        aria-label={tr('Search settings')}
        bind:value={query}
        onkeydown={onSearchKey}
      />
      {#if !query}<kbd>/</kbd>{/if}
    </label>
    <div class="chips">
    {#each terms.length ? SECTIONS.filter((s) => shown.has(s.id)) : ENTRIES.map((e) => e[0]) as s (s.id)}
      {@const on = !terms.length && entry[0].id === s.id}
      <button class="ghost" class:current={on} aria-current={on ? 'true' : undefined} onclick={() => show(s.id)}>
        <Icon name={s.icon} size={16} />
        {tr(s.label)}
      </button>
    {/each}
    </div>
    {#if shown.size === 0}<p class="no-match">{tr('No settings match “{query}”.', { query: query.trim() })}</p>{/if}
  </nav>

  <div class="scroller" bind:this={scroller}>
    {#if !terms.length && entry.length > 1}
      <nav class="parts" aria-label={tr(entry[0].label)}>
        {#each entry as s (s.id)}
          <button class:on={current === s.id} aria-current={current === s.id ? 'page' : undefined} onclick={() => show(s.id)}>
            <Icon name={s.icon} size={14} />
            {tr(s.label)}
          </button>
        {/each}
      </nav>
    {/if}
    {#snippet head(id: string, title: string)}
      {@const icon = SECTIONS.find((s) => s.id === id)!.icon}
      <header>
        <span class="stamp" aria-hidden="true"><Icon name={icon} size={22} /></span>
        <div class="titles">
          <h2>{title}</h2>
          <p class="summary">{summary[id]}</p>
        </div>
      </header>
    {/snippet}

    <!-- Appearance -->
    <section id="appearance" hidden={!visible('appearance')}>
      {@render head('appearance', tr('Appearance'))}
      <div class="card">
        <SettingRow label={tr('Language')} description={tr('Menus, buttons and messages. Your books stay as they are.')}>
          <Select id="language" label={tr('Language')} value={ui.value.language} options={[{ value: 'system', label: tr('Same as the system') }, ...LANGUAGES.map((l) => ({ value: l.code, label: l.name, lang: l.code }))]} onchange={(language) => ui.update({ language })} />
        </SettingRow>
        <SettingRow label={tr('Theme')} description={tr('Follow the system, or keep Biblion light or dark.')} wide>
          <div class="themes" role="radiogroup" aria-label={tr('Theme')}>
            {#each THEME_OPTIONS as t (t.id)}
              <button
                class="theme-card"
                class:active={ui.value.theme === t.id}
                role="radio"
                aria-checked={ui.value.theme === t.id}
                onclick={() => ui.update({ theme: t.id })}
              >
                <span class="mock {t.id}" aria-hidden="true">
                  <span class="mock-side"></span>
                  <span class="mock-main">
                    <span class="mock-bar"></span>
                    <span class="mock-books"><i></i><i></i><i></i></span>
                  </span>
                </span>
                <span class="theme-label">{tr(t.label)}</span>
              </button>
            {/each}
          </div>
        </SettingRow>
        <SettingRow label={tr('Accent colour')} description={tr('Buttons, progress and highlights in the library.')}>
          <div class="accents" role="radiogroup" aria-label={tr('Accent colour')}>
            {#each Object.entries(ACCENTS) as [id, a] (id)}
              <button
                class="swatch"
                class:active={ui.value.accent === id}
                style:--c={ui.dark ? a.dark : a.light}
                role="radio"
                aria-checked={ui.value.accent === id}
                title={tr(a.label)}
                aria-label={tr(a.label)}
                onclick={() => ui.update({ accent: id as AccentId })}
              >
                {#if ui.value.accent === id}<Icon name="check" size={13} strokeWidth={3} />{/if}
              </button>
            {/each}
          </div>
        </SettingRow>
      </div>

      <h3>{tr('Effects')}</h3>
      <div class="card">
        <SettingRow label={tr('How much Biblion moves')} description={tr('Fewer effects run lighter on modest computers. The system “reduce motion” setting is always respected.')} wide>
          <div class="effects" role="radiogroup" aria-label={tr('Effects')}>
            {#each EFFECTS as e (e.id)}
              <button
                class="effect-card"
                aria-label={tr(e.label)}
                title={tr(e.note)}
                class:active={ui.value.effects === e.id}
                role="radio"
                aria-checked={ui.value.effects === e.id}
                onclick={() => ui.update({ effects: e.id })}
              >
                <span class="fx-mock {e.id}" aria-hidden="true"><i class="fx-book"></i><i class="fx-line"></i><i class="fx-line short"></i></span>
                <span class="effect-name">{tr(e.label)}</span>
                <span class="effect-note">{tr(e.note)}</span>
              </button>
            {/each}
          </div>
        </SettingRow>
      </div>

      <h3>{tr('Covers')}</h3>
      <div class="card">
        <SettingRow label={tr('Cover size')} description={tr('How big books are in the grid.')}>
          <div class="segmented">
            {#each SIZES as s (s.id)}
              <button class:active={ui.value.coverSize === s.id} onclick={() => ui.update({ coverSize: s.id })}>
                <span class="size-preview" style:width="{s.w}px" style:height="{s.w * 1.5}px"></span>
                {tr(s.label)}
              </button>
            {/each}
          </div>
        </SettingRow>
        <Switch
          label={tr('Titles under covers')}
          description={tr('Show the title and author below each cover in the grid.')}
          checked={ui.value.showCaptions}
          onchange={(v) => ui.update({ showCaptions: v })}
        />
        <SettingRow label={tr('Audiobooks look like')} description={tr('A CD or a cassette that turns while you listen, or just the cover.')}>
          <div class="looks">
            {#each LOOKS as l (l.id)}
              <button class:active={ui.value.audioLook === l.id} aria-pressed={ui.value.audioLook === l.id} onclick={() => ui.update({ audioLook: l.id })}>
                <span style:width="{46 * AUDIO_RATIO[l.id]}px"><AudioArt title="" look={l.id} progress={0.3} /></span>
                {tr(l.label)}
              </button>
            {/each}
          </div>
        </SettingRow>
      </div>

      <h3>{tr('Window')}</h3>
      <div class="card">
        <Switch
          label={tr('Compact sidebar')}
          description={tr('Show only icons in the sidebar. Toggle it any time with Ctrl+B.')}
          checked={ui.value.sidebarCollapsed}
          onchange={(v) => ui.update({ sidebarCollapsed: v })}
        />
        <Switch
          label={tr('Library search always visible')}
          description={tr('Off, the bar stays out of the way and opens with Ctrl+K. Each screen keeps its own search, with Ctrl+F.')}
          checked={ui.value.searchAlways}
          onchange={(v) => ui.update({ searchAlways: v })}
        />
      </div>
    </section>

    <!-- Library -->
    <section id="library" hidden={!visible('library')}>
      {@render head('library', tr('Library'))}
      <h3>{tr('Library folders')}</h3>
      <div class="card">
        <p class="hint">{tr('Biblion looks for books in these folders and all their subfolders, wherever they are; it only reads them. Say what each one holds: audio is only taken from folders with audiobooks, so your music never mixes with your books.')}</p>
        {#each libraryFolders as f (f.path)}
          {@const ours = isBiblions(f.path)}
          <div class="folder lib" in:rise={{ y: 4, duration: 200 }}>
            <span class="chip"><Icon name={f.audio && !f.books ? 'headphones' : 'folder'} size={16} /></span>
            <span class="where">
              <span class="path" title={f.path}>{f.path}</span>
              {#if ours}<small class="ours">{tr('Biblion’s own: change it under Locations')}</small>{/if}
            </span>
            {#if !ours}
              <Select compact label={tr('What it holds')} value={kindOf(f)} options={KIND_OPTIONS} disabled={scan.running} onchange={(k) => setKind(f, k)} />
              <button class="ghost" disabled={scan.running} onclick={() => removeLibraryFolder(f)}>{tr('Remove')}</button>
            {:else}
              <span class="kind">{tr(KIND_OPTIONS.find((o) => o.value === kindOf(f))!.label)}</span>
            {/if}
          </div>
        {:else}
          <p class="muted">{tr('No folders yet.')}</p>
        {/each}
        {#if folderError}<p class="error">{folderError}</p>{/if}
        {#if audioError}<p class="error">{audioError}</p>{/if}
        <div class="buttons">
          <button onclick={addFolder} disabled={scan.running}><Icon name="plus" size={15} /> {tr('Add folder…')}</button>
          <button class="ghost" onclick={addAudioFolder} disabled={scan.running}><Icon name="headphones" size={15} /> {tr('Add audiobook folder…')}</button>
        </div>
      </div>

      <h3>{tr('Locations')}</h3>
      <div class="card locations">
        <p class="hint">{tr('Where Biblion keeps what it downloads and its own files. Your library folders above are only read; nothing is ever downloaded into them unless you choose so here.')}</p>
        {#if home}
          <div class="folder service place main">
            <span class="chip"><Icon name="books" size={16} /></span>
            <span class="where">
              <strong>{tr('The Biblion folder')}</strong>
              {#if home.folder}<span class="path" title={home.folder}>{home.folder}</span>{:else}<small>{tr('Not made yet')}</small>{/if}
            </span>
            {#if home.folder}<button class="ghost" onclick={() => reveal(home!.folder!)} title={tr('Open folder')}><Icon name="folder" size={15} /></button>{/if}
            <button onclick={changeBiblionFolder}>{home.folder ? tr('Change…') : tr('Choose…')}</button>
          </div>
        {/if}
        {#each folders.list as f (f.service)}
          {@const s = SERVICES[f.service]}
          {@const inside = !!home?.folder && !!f.folder && isInside(f.folder, home.folder)}
          <div class="folder service place">
            <span class="chip"><Icon name={s.icon} size={16} /></span>
            <span class="where">
              <strong>{tr(s.name)}</strong>
              {#if f.folder}
                <span class="path" title={f.folder}>{f.folder}</span>
                {#if !f.available}<small class="error">{tr('Not available now: is the drive connected?')}</small>{:else}<small>{tr(s.layout)}</small>{/if}
              {:else}
                <small>{tr('Not chosen yet. Suggested: {path}', { path: f.suggested })}</small>
              {/if}
            </span>
            {#if home?.folder && f.folder && !inside}
              <button class="ghost" onclick={() => chooseDownloadFolder(f, f.suggested)}>{tr('Use the Biblion folder')}</button>
            {/if}
            {#if f.folder && f.available}<button class="ghost" onclick={() => reveal(f.folder!)} title={tr('Open folder')}><Icon name="folder" size={15} /></button>{/if}
            <button onclick={() => chooseDownloadFolder(f)}>{f.folder ? tr('Change…') : tr('Choose…')}</button>
          </div>
        {/each}
        {#if home}
          <div class="folder service place">
            <span class="chip"><Icon name="layers" size={16} /></span>
            <span class="where">
              <strong>{tr('Biblion’s data')}</strong>
              <span class="path" title={home.data}>{home.data}</span>
              <small>{tr('Your library, notes, settings, covers, voices and dictionaries. It moves with the Biblion folder.')}</small>
            </span>
            <button class="ghost" onclick={() => reveal(home!.data)} title={tr('Open folder')}><Icon name="folder" size={15} /></button>
          </div>
        {/if}
        {#if moving}<p class="hint" role="status"><span class="spin"></span> {tr('Moving…')}</p>{/if}
        {#if folderServiceError}<p class="error" role="alert">{folderServiceError}</p>{/if}
        {#if movedNote}<p class="hint" role="status">{movedNote}</p>{/if}
      </div>

      <h3>{tr('Keeping up to date')}</h3>
      <div class="card">
        <SettingRow label={tr('Look for changes')} description={lastScan}>
          {#if scan.running}
            <button onclick={() => scan.cancel()}>{tr('Cancel scan')}</button>
          {:else}
            <button disabled={roots.length + audioRoots.length === 0} onclick={() => scan.start(true)} title={tr('Read every file again')}>{tr('Full rescan')}</button>
            <button class="primary" disabled={roots.length + audioRoots.length === 0} onclick={() => scan.start()}>{tr('Scan now')}</button>
          {/if}
        </SettingRow>
        {#if scan.running}
          <div class="progress"><div style:width="{(scan.fraction ?? 0.05) * 100}%"></div></div>
          <p class="hint">
            {scan.phase === 'walking'
              ? tr('Looking for books… {found} found', { found: formatCount(scan.found) })
              : tr('Reading {done} of {total}…', { done: formatCount(scan.done), total: formatCount(scan.total) })}
          </p>
        {/if}
        <Switch
          label={tr('Watch folders for changes')}
          description={tr('Books you add, move or delete in these folders show up on their own, a few seconds later. Files still downloading are read again once they settle.')}
          checked={watchFolders}
          onchange={setWatch}
        />
        <Switch
          label={tr('Look for new books at startup')}
          description={tr('A quick check each time Biblion opens. Unchanged files are skipped, so it takes seconds even for large libraries.')}
          checked={ui.value.scanOnStartup}
          onchange={(v) => ui.update({ scanOnStartup: v })}
        />
      </div>

      <h3>{tr('Maintenance')}</h3>
      <div class="card">
        <SettingRow label={tr('Library health')} description={tr('Duplicates, missing files and books that could not be read.')}>
          <button onclick={() => nav.go({ name: 'health' })}><Icon name="pulse" size={15} /> {tr('Open')}</button>
        </SettingRow>
      </div>
    </section>

    <!-- Reading -->
    <section id="reading" hidden={!visible('reading')}>
      {@render head('reading', tr('Reading'))}
      <p class="hint">{tr('How your books open. What you change while reading is saved here too.')}</p>
      <ReadingSettings />

      <h3>{tr('Reading goal')}</h3>
      <div class="card">
        <SettingRow label={tr('Books to finish each year')} description={tr('Your progress is shown in Stats. Leave it at 0 for no goal.')}>
          <div class="goal">
            <button aria-label={tr('One book less')} disabled={ui.value.readingGoal <= 0} onclick={() => ui.update({ readingGoal: ui.value.readingGoal - 1 })}>
              <Icon name="minus" size={14} />
            </button>
            <input
              type="number"
              min="0"
              max="1000"
              aria-label={tr('Books to finish each year')}
              value={ui.value.readingGoal}
              onchange={(e) => {
                ui.update({ readingGoal: Number(e.currentTarget.value) || 0 })
                e.currentTarget.value = String(ui.value.readingGoal)
              }}
            />
            <button aria-label={tr('One book more')} disabled={ui.value.readingGoal >= 1000} onclick={() => ui.update({ readingGoal: ui.value.readingGoal + 1 })}>
              <Icon name="plus" size={14} />
            </button>
          </div>
        </SettingRow>
      </div>
    </section>

    <!-- Read aloud -->
    <section id="voice" hidden={!visible('voice')}>
      {@render head('voice', tr('Read aloud'))}
      <p class="hint">{tr('Open a book made of text and press the headphones: the voice reads, the sentence is marked and the pages turn on their own.')}</p>
      <div
        class="card reader-settings"
        style:--r-bg="var(--surface)"
        style:--r-fg="var(--text)"
        style:--r-link="var(--accent)"
        style:--r-border="var(--border)"
        style:--r-muted="var(--muted)"
        style:--r-hover="color-mix(in srgb, var(--text) 6%, transparent)"
      >
        <VoicePanel wide />
      </div>
    </section>

    <!-- Dictionaries -->
    <section id="dictionaries" hidden={!visible('dictionaries')}>
      {@render head('dictionaries', tr('Dictionaries'))}
      <p class="hint">{tr('While reading, select a word and choose “Define”. Your dictionaries are asked first, and they work offline.')}</p>
      <h3>{tr('Your dictionaries')}</h3>
      <div class="card">
        {#each dictionaries.installed as d (d.id)}
          <div class="folder" in:rise={{ y: 4, duration: 200 }}>
            <span class="chip"><Icon name="define" size={16} /></span>
            <span class="dict-name">{d.name}</span>
            <span class="muted dict-count">{trn(d.word_count, '{n} word', '{n} words')}</span>
            {#if d.about}
              <button class="ghost" aria-expanded={credits === d.id} onclick={() => (credits = credits === d.id ? null : d.id)}>{tr('Credits')}</button>
            {/if}
            <button class="ghost" onclick={() => removeDictionary(d)}>{tr('Remove')}</button>
          </div>
          {#if credits === d.id && d.about}<p class="credits">{markupToText(d.about)}</p>{/if}
        {:else}
          <p class="muted">{tr('No offline dictionaries yet.')}</p>
        {/each}
        {#if dictError}<p class="error">{dictError}</p>{/if}
        <div class="buttons">
          <button onclick={addDictionary} disabled={installing}>
            <Icon name="plus" size={15} />
            {installing ? tr('Installing…') : tr('Add dictionary…')}
          </button>
          <span class="hint inline">.ifo, .zip, .tar.gz, .tar.xz, .tar.zst</span>
        </div>
      </div>

      <h3>{tr('Download dictionaries')}</h3>
      <div class="card"><DictionaryStore /></div>

      <h3>{tr('When a word is not found')}</h3>
      <div class="card">
        <SettingRow label={tr('Online lookups')} description={ui.value.onlineWords ? tr('On: Wiktionary is asked.') : tr('Off: nothing is asked online.')}>
          <button onclick={() => show('privacy')}>{tr('Online services')}</button>
        </SettingRow>
      </div>
    </section>

    <!-- Ambience -->
    <section id="ambience" hidden={!visible('ambience')}>
      {@render head('ambience', tr('Ambience'))}
      <p class="hint">
        {tr('A soundscape made live for reading: it never repeats, follows the time of day and answers your page turns. Mix in rain, a fireplace or the sea, add your own music, and let it fade out with the sleep timer.')}
      </p>
      <div class="card ambience-card">
        <AmbiencePanel />
      </div>
    </section>

    <!-- Backup -->
    <section id="backup" hidden={!visible('backup')}>
      {@render head('backup', tr('Backup'))}
      <p class="hint">
        {tr('Your highlights, notes, reading progress, collections and reading time live in Biblion’s database. A backup keeps them safe, and brings them back on this computer or another one, even if your books moved.')}
      </p>
      {#if backupMessage}<p class="hint backup-message" role="status">{backupMessage}</p>{/if}
      {#if backupError}<p class="error">{backupError}</p>{/if}

      <h3>{tr('Make a copy')}</h3>
      <div class="card">
        <SettingRow label={tr('Back up to a file')} description={tr('Everything in one small file.')}>
          <button class="primary" disabled={!!backupBusy} onclick={saveBackup}><Icon name="save" size={15} /> {tr('Back up now…')}</button>
        </SettingRow>
        <Switch
          label={tr('Automatic backups')}
          description={tr('A copy every day in Biblion’s data folder. The last seven are kept.')}
          checked={autoBackup}
          onchange={setAutoBackup}
        />
      </div>

      <h3>{tr('Restore')}</h3>
      <div class="card">
        <SettingRow label={tr('From a file')} description={tr('See what changes before anything does.')}>
          <button disabled={!!backupBusy} onclick={() => restoreBackup(null)}>{tr('Restore from a file…')}</button>
        </SettingRow>
        <Switch
          label={tr('Also restore preferences')}
          description={tr('Reading, appearance and ambience settings from the backup replace yours. Library folders never change.')}
          checked={restorePrefs}
          onchange={(v) => (restorePrefs = v)}
        />
        {#if autoBackups.length}
          <SettingRow label={tr('From an automatic backup')} wide>
            <ul class="auto-backups">
              {#each autoBackups as b (b.path)}
                <li>
                  <Icon name="clock" size={14} />
                  <span class="when">{formatDate(b.created_at)}</span>
                  <span class="size">{formatBytes(b.size)}</span>
                  <span class="spacer"></span>
                  <button class="ghost small" disabled={!!backupBusy} onclick={() => restoreBackup(b.path)}>{tr('Restore')}</button>
                </li>
              {/each}
            </ul>
          </SettingRow>
        {/if}
      </div>

      <h3>{tr('Your files')}</h3>
      <div class="card">
        <SettingRow label={tr('Highlights and notes')} description={tr('Every highlight and note, book by book.')}>
          <button disabled={!!backupBusy} onclick={exportAllNotes}>{tr('Export notes as Markdown…')}</button>
        </SettingRow>
        <SettingRow label={tr('Library data')} description={dataDir || '…'}>
          <button class="ghost" onclick={copyDataDir}><Icon name={copied ? 'check' : 'copy'} size={15} /> {copied ? tr('Copied') : tr('Copy path')}</button>
        </SettingRow>
        <SettingRow label={tr('Daily copies')} description={tr('The folder where automatic backups are kept.')}>
          <button class="ghost" onclick={showBackupsFolder}><Icon name="folder" size={15} /> {tr('Show folder')}</button>
        </SettingRow>
      </div>
    </section>

    <!-- Privacy -->
    <section id="privacy" hidden={!visible('privacy')}>
      {@render head('privacy', tr('Online services'))}
      <p class="hint">
        {tr('Biblion works offline. It has no account and sends no usage data. These are the only things that can reach the internet, and only if you allow them.')}
      </p>
      <h3>{tr('Dictionaries')}</h3>
      <div class="card">
        <Switch
          label={tr('Look words up online')}
          description={tr('When no offline dictionary knows a word, ask Wiktionary. Only the word is sent.')}
          checked={ui.value.onlineWords}
          onchange={(v) => ui.update({ onlineWords: v })}
        />
        <Switch
          label={tr('Download dictionaries')}
          description={tr('Shows the free dictionaries of Wiktionary and FreeDict and installs the ones you choose. Only the name of the dictionary is asked for.')}
          checked={dictionaries.enabled}
          onchange={(v) => dictionaries.set(v).catch(() => {})}
        />
      </div>

      <h3>{tr('Catalogs')}</h3>
      <div class="card">
        <Switch
          label={tr('Open book catalogs')}
          description={tr('Lets you browse and download from the OPDS catalogs you add, such as your own Calibre-Web, Komga, Kavita or Suwayomi. Only those servers are contacted, with the login you give them.')}
          checked={catalogs.enabled}
          onchange={(v) => catalogs.set(v).catch(() => {})}
        />
      </div>

      <h3>{tr('Manga')}</h3>
      <div class="card">
        <Switch
          label={tr('Manga')}
          description={tr('Downloads the manga engine (Suwayomi, with its Java) from GitHub and Adoptium, and lets the sources you add reach their sites. The engine runs on this computer only, and only while it is used.')}
          checked={manga.enabled}
          onchange={(v) => manga.set(v).catch(() => {})}
        />
        {#if manga.enabled}
          <Switch
            label={tr('Sources for adults')}
            description={tr('Lists the sources and results meant for adults. Hidden while this is off.')}
            checked={ui.value.mangaAdult}
            onchange={(v) => ui.update({ mangaAdult: v })}
          />
        {/if}
        {#if manga.engine?.installed}
          <SettingRow label={tr('Manga engine')} description={tr('Kept in Biblion’s data folder, with your sources. Removing it frees {size}; it comes back when you use manga again.', { size: formatBytes(manga.engine.size) })}>
            <button class="ghost" onclick={removeEngine}>{tr('Remove')}</button>
          </SettingRow>
        {/if}
      </div>

      <h3>{tr('Voices')}</h3>
      <div class="card">
        <Switch label={tr('Download voices')} description={tr('Gets the voices that read aloud from Hugging Face and GitHub, only when you ask. They work offline after that, and what you read is never sent.')} checked={voices.enabled} onchange={(v) => voices.set(v).catch(() => {})} />
      </div>

      <h3>{tr('Book details')}</h3>
      <div class="card">
        <Switch
          label={tr('Find book details online')}
          description={tr('From a book’s details, search Open Library (books) and AniList (manga, manhwa, light novels) at once for its cover, description and subjects. Only the title, author and ISBN you search for are sent, and nothing changes until you choose it.')}
          checked={onlineMetadata.enabled}
          onchange={(v) => onlineMetadata.set(v).catch(() => {})}
        />
        {#if onlineMetadata.enabled}
          <Switch
            label={tr('Comics from Grand Comics Database')}
            description={tr('For comics, the search above also asks comics.org for the authors, date and publisher of each issue. Only the title is sent. Its data is licensed CC BY-SA 4.0.')}
            checked={onlineComics.enabled}
            onchange={(v) => onlineComics.set(v).catch(() => {})}
          />
        {/if}
      </div>

      <h3>{tr('Authors')}</h3>
      <div class="card">
        <Switch
          label={tr('Author photos and biographies')}
          description={tr('When you open an author, asks Wikipedia for a photo and a short biography. Only the author’s name is sent, and what is found stays on your computer.')}
          checked={onlineAuthors.enabled}
          onchange={(v) => onlineAuthors.set(v).catch(() => {})}
        />
      </div>

      <h3>{tr('Free books')}</h3>
      <div class="card">
        {#each SOURCES as s (s.id)}
          <Switch
            label={s.one === 'audiobook' ? tr('Free audiobooks from {source}', { source: s.name }) : tr('Free books from {source}', { source: s.name })}
            description={`${tr(s.what)} ${tr(s.sends)}`}
            checked={free.on.includes(s.id)}
            onchange={(v) => free.turn(s.id, v).catch(() => {})}
          />
        {/each}
      </div>

      <h3>{tr('Updates')}</h3>
      <div class="card">
        <Switch
          label={tr('Look for new versions when Biblion opens')}
          description={tr('Only asks GitHub which version is the newest, and tells you; nothing is installed until you choose it.')}
          checked={updates.auto}
          onchange={(v) => updates.setAuto(v).catch(() => {})}
        />
      </div>

      <h3>{tr('On this computer')}</h3>
      <div class="card"><Downloaded onstore={(id) => show(id)} /></div>
    </section>

    <!-- Touchpad & mouse -->
    <section id="gestures" hidden={!visible('gestures')}>
      {@render head('gestures', tr('Touchpad & mouse'))}
      <GestureSettings />
    </section>

    <!-- Keyboard -->
    <section id="keyboard" hidden={!visible('keyboard')}>
      {@render head('keyboard', tr('Keyboard'))}
      <div class="card"><ShortcutList /></div>
    </section>

    <!-- About -->
    <section id="about" hidden={!visible('about')}>
      {@render head('about', tr('About'))}
      <About onlicences={() => (licences = true)} />
    </section>
  </div>
</div>
</div>

{#if licences}
  {#await import('../components/Licences.svelte') then { default: Licences }}
    <Licences onclose={() => (licences = false)} />
  {/await}
{/if}

<style>
  .room {
    height: 100%;
    container: settings / inline-size;
  }

  .settings {
    display: grid;
    grid-template-columns: clamp(200px, 24%, 236px) minmax(0, 1fr);
    height: 100%;
  }

  .index {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 22px 12px 22px 28px;
    overflow-y: auto;
  }



  h1 {
    margin: 0 0 14px;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
  }

  .find {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
    padding: 7px 10px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--muted);
    transition:
      border-color 160ms ease,
      box-shadow 160ms ease;
  }

  .find:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .find input {
    flex: 1;
    min-width: 0;
    padding: 0;
    border: none;
    outline: none;
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 13px;
  }

  .find input::-webkit-search-cancel-button {
    display: none;
  }

  .find kbd {
    padding: 0 6px;
  }

  .chips {
    display: contents;
  }

  .no-match {
    margin: 12px 10px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .index button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border-radius: 8px;
    color: var(--muted);
    text-align: left;
  }

  /* A ribbon marks the open panel, as in a book. */
  .index button.current {
    position: relative;
    color: var(--accent);
    background: var(--accent-soft);
    font-weight: 600;
  }

  .index button.current::after {
    content: '';
    position: absolute;
    top: -2px;
    right: 5px;
    width: 8px;
    height: 24px;
    background: var(--accent);
    clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 76%, 0 100%);
    transform-origin: top;
    animation: ribbon 320ms var(--ease);
  }

  @keyframes ribbon {
    from {
      transform: scaleY(0);
    }
  }

  .scroller {
    position: relative;
    min-width: 0;
    overflow-x: hidden;
    overflow-y: auto;
    padding: 22px 36px 80px 12px;
  }

  /* The parts of an entry, such as Reading: on paper, aloud, dictionaries. */
  .parts {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 2px;
    margin-bottom: 18px;
    padding: 3px;
    border-radius: 12px;
    background: var(--surface-2);
  }

  .parts button {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 13px;
    border: none;
    border-radius: 9px;
    background: none;
    color: var(--muted);
    font-size: 13px;
  }

  .parts button.on {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
    box-shadow: var(--shadow);
  }

  section {
    max-width: 1280px;
    padding-bottom: 36px;
    margin-bottom: 8px;
  }

  /* Runs each time a panel is shown. */
  section:not([hidden]) {
    animation: panel-in 260ms var(--ease);
  }

  section[hidden] {
    display: none;
  }

  @keyframes panel-in {
    from {
      opacity: 0;
      translate: 0 8px;
    }
  }

  header {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 18px;
  }

  .stamp {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 46px;
    height: 46px;
    border-radius: 13px;
    color: var(--accent);
    background: var(--accent-soft);
  }

  .titles {
    min-width: 0;
  }

  h2 {
    margin: 0 0 3px;
    font-family: var(--serif);
    font-size: 26px;
    font-weight: 600;
    line-height: 1.15;
  }

  .summary {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }

  h3 {
    margin: 28px 0 10px;
    font-family: var(--serif);
    font-size: 17px;
    font-weight: 600;
  }

  .hint {
    max-width: 88ch;
    margin: 4px 0 10px;
    font-size: 13px;
    color: var(--muted);
    line-height: 1.55;
  }

  .card {
    padding: 4px 20px;
    margin-top: 12px;
    border-radius: 14px;
    border: 1px solid var(--border);
    background: var(--surface);
  }

  .card :is(button:not(.swatch, .theme-card, .select), input) {
    border-radius: 9px;
  }

  .card > .hint:first-child {
    margin-top: 14px;
  }

  /* Every row in a card is divided from the next. */
  .card > :global(:is(.row, .setting) + :is(.row, .setting)) {
    border-top: 1px solid var(--border);
  }

  .card > :global(.row) {
    padding: 14px 0;
  }

  /* Theme cards with a tiny mock-up of the app. */
  .themes {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 14px;
  }

  .effects {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 10px;
    width: 100%;
  }

  .effect-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    padding: 8px 8px 10px;
    border-radius: 14px;
    border: 2px solid var(--border);
    background: var(--surface);
    text-align: left;
    transition:
      border-color 200ms ease,
      transform 220ms var(--ease);
  }

  .effect-card:hover:not(:disabled) {
    transform: translateY(-2px);
    background: var(--surface);
  }

  .effect-card.active {
    border-color: var(--accent);
    box-shadow: 0 0 0 4px var(--accent-soft);
  }

  .effect-name {
    margin-top: 4px;
    padding: 0 4px;
    font-weight: 600;
  }

  .effect-note {
    padding: 0 4px;
    color: var(--muted);
    font-size: 0.82rem;
    line-height: 1.4;
  }

  /* A tiny scene: a book and two lines, still, lifted, or lifted with light. */
  .fx-mock {
    position: relative;
    width: 100%;
    height: 64px;
    border-radius: 8px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .fx-book {
    position: absolute;
    left: 14px;
    bottom: 10px;
    width: 26px;
    height: 40px;
    border-radius: 2px 5px 5px 2px;
    background: linear-gradient(155deg, color-mix(in srgb, var(--accent) 80%, white), color-mix(in srgb, var(--accent) 55%, black));
  }

  .fx-line {
    position: absolute;
    left: 52px;
    top: 20px;
    width: 55%;
    height: 6px;
    border-radius: 3px;
    background: var(--border);
  }

  .fx-line.short {
    top: 34px;
    width: 35%;
  }

  .fx-mock.subtle .fx-book,
  .fx-mock.full .fx-book {
    transform: translateY(-4px);
    box-shadow: 0 8px 14px rgb(0 0 0 / 0.35);
  }

  .fx-mock.subtle .fx-line.short,
  .fx-mock.full .fx-line.short {
    background: var(--accent);
  }

  .fx-mock.full .fx-book {
    transform: translateY(-5px) rotate(-5deg);
  }

  .fx-mock.full .fx-line.short {
    box-shadow: 0 0 10px var(--accent);
  }

  .fx-mock.full::after {
    content: '';
    position: absolute;
    inset: 0;
    background: radial-gradient(90px circle at 28% 30%, color-mix(in srgb, var(--accent) 22%, transparent), transparent 70%);
  }

  .theme-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    border-radius: 14px;
    border: 2px solid var(--border);
    background: var(--surface);
    transition:
      border-color 200ms ease,
      transform 220ms var(--ease);
  }

  .theme-card:hover:not(:disabled) {
    transform: translateY(-2px);
    background: var(--surface);
  }

  .theme-card.active {
    border-color: var(--accent);
    box-shadow: 0 0 0 4px var(--accent-soft);
  }

  .mock {
    display: flex;
    height: 74px;
    border-radius: 8px;
    overflow: hidden;
    --m-bg: #f6f1e7;
    --m-side: #efe7d8;
    --m-line: #ddd0b8;
    --m-book: #c9b48e;
  }

  .mock.dark {
    --m-bg: #17181a;
    --m-side: #1b1c1f;
    --m-line: #34353a;
    --m-book: #5a5d66;
  }

  .mock.system {
    background: linear-gradient(115deg, #f6f1e7 50%, #17181a 50%);
    --m-bg: transparent;
    --m-side: rgb(128 128 128 / 0.2);
    --m-line: rgb(128 128 128 / 0.45);
    --m-book: rgb(128 128 128 / 0.55);
  }

  .mock-side {
    width: 24%;
    background: var(--m-side);
  }

  .mock-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    background: var(--m-bg);
  }

  .mock-bar {
    width: 60%;
    height: 7px;
    border-radius: 4px;
    background: var(--m-line);
  }

  .mock-books {
    display: flex;
    gap: 6px;
  }

  .mock-books i {
    width: 18px;
    height: 27px;
    border-radius: 2px;
    background: var(--m-book);
  }

  .mock-books i:nth-child(2) {
    background: var(--accent);
  }

  .theme-label {
    font-weight: 600;
    text-align: center;
  }

  .accents {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .swatch {
    display: grid;
    place-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border-radius: 50%;
    border: none;
    background: var(--c);
    color: #fff;
    box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.15);
    transition: transform 220ms var(--ease);
  }

  .swatch:hover:not(:disabled) {
    background: var(--c);
    transform: scale(1.12);
  }

  .swatch.active {
    transform: scale(1.12);
    box-shadow:
      0 0 0 3px var(--surface),
      0 0 0 5px var(--c);
  }

  .segmented {
    display: inline-flex;
    gap: 4px;
    padding: 3px;
    border-radius: 11px;
    background: var(--surface-2);
  }

  .segmented button {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 12px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--muted);
  }

  .segmented button.active {
    background: var(--surface);
    color: var(--accent);
    font-weight: 600;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.15);
  }

  .size-preview {
    border-radius: 2px;
    background: currentColor;
    opacity: 0.6;
  }

  .folder {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 0;
    border-bottom: 1px solid var(--border);
    color: var(--muted);
  }

  .lib .where {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .lib .ours,
  .lib .kind {
    color: var(--muted);
    font-size: 11.5px;
  }

  .place.main {
    margin: 0 -14px;
    padding: 12px 14px;
    border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--border));
    border-radius: 14px;
    background: color-mix(in srgb, var(--accent) 7%, transparent);
  }

  .place .chip {
    color: var(--accent);
  }

  .spin {
    display: inline-block;
    width: 12px;
    height: 12px;
    margin-right: 6px;
    vertical-align: -2px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .service .where {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .service strong {
    color: var(--text);
    font-size: 13.5px;
  }

  .service .path {
    flex: none;
  }

  .service small {
    font-size: 11.5px;
    overflow-wrap: anywhere;
  }

  .chip {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 32px;
    height: 32px;
    border-radius: 9px;
    color: var(--accent);
    background: var(--accent-soft);
  }

  .path {
    flex: 1;
    min-width: 0;
    font-family: ui-monospace, monospace;
    font-size: 12px;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 12px 0;
  }

  .buttons button,
  .card :global(.setting button) {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }

  .backup-message {
    margin: 12px 0 0;
    color: var(--text);
  }

  .auto-backups {
    flex: 1;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .auto-backups li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-top: 1px solid var(--border);
    font-size: 13px;
    color: var(--muted);
  }

  .auto-backups .when {
    color: var(--text);
  }

  button.small {
    padding: 4px 10px;
    font-size: 12px;
  }

  .goal {
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    background: var(--surface-2);
  }

  .goal button {
    justify-content: center;
    width: 34px;
    height: 30px;
    padding: 0;
    border: none;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.14);
  }

  .goal input {
    width: 56px;
    padding: 4px;
    border: none;
    background: none;
    font-weight: 600;
    text-align: center;
    -moz-appearance: textfield;
    appearance: textfield;
  }

  .goal input::-webkit-inner-spin-button {
    display: none;
  }

  .spacer {
    flex: 1;
  }

  .progress {
    height: 6px;
    border-radius: 3px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .progress div {
    height: 100%;
    background: var(--accent);
    transition: width 200ms linear;
  }

  .reader-settings {
    padding: 20px;
  }

  .folder button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }

  .ambience-card {
    padding: 20px;
  }

  .dict-name {
    flex: 1;
    min-width: 0;
    color: var(--text);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .looks {
    display: flex;
    gap: 10px;
  }

  .looks button {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 16px 8px;
    border-radius: 12px;
    font-size: 13px;
  }

  .looks .active {
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: 0 0 0 1px var(--accent);
    font-weight: 600;
  }

  .credits {
    max-height: 240px;
    margin: 0;
    padding: 12px 0 12px 42px;
    overflow-y: auto;
    border-bottom: 1px solid var(--border);
    font-size: 12.5px;
    line-height: 1.55;
    white-space: pre-line;
    color: var(--muted);
    user-select: text;
  }

  .dict-count {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .text-link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    text-decoration: underline;
    font-size: inherit;
  }

  .hint.inline {
    margin: 0;
    align-self: center;
  }

  kbd {
    font-family: inherit;
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 5px;
    border: 1px solid var(--border);
    border-bottom-width: 2px;
    background: var(--surface);
  }

  /* Narrow: the sections become a row of chips above, the page below. */
  @container settings (max-width: 720px) {
    .settings {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr);
    }

    .index {
      flex-direction: row;
      flex-wrap: wrap;
      align-items: center;
      gap: 6px;
      padding: 16px 18px 10px;
      overflow: visible;
      border-bottom: 1px solid var(--border);
    }

    h1 {
      margin: 0 auto 0 0;
      font-size: 22px;
    }

    .find {
      margin: 0;
      width: min(240px, 50%);
    }

    .chips {
      display: flex;
      flex: 1 1 100%;
      gap: 4px;
      margin: 4px -18px 0;
      padding: 0 18px 2px;
      overflow-x: auto;
      scrollbar-width: none;
      mask-image: linear-gradient(90deg, transparent, #000 18px, #000 calc(100% - 28px), transparent);
    }

    .index button {
      flex: none;
      padding: 6px 11px;
      border-radius: 999px;
      font-size: 13px;
    }

    .index button.current::after {
      display: none;
    }

    .scroller {
      padding: 18px 18px 60px;
    }
  }
</style>
