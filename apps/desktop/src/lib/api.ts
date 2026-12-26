// Typed wrappers around the Tauri commands in src-tauri/src/commands.rs.

import { msg, tr } from './i18n.svelte'
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type {
  CatalogFeed,
  CatalogInfo,
  CatalogWanted,
  Annotation,
  AnnotationEntry,
  AnnotationQuery,
  AudioBookInfo,
  AuthorEntry,
  Book,
  BookId,
  BookStats,
  BookQuery,
  BookSummary,
  CmdError,
  Definition,
  DictionaryInfo,
  DictionaryOffers,
  EmbedPlan,
  EmbedReport,
  Format,
  FreeBook,
  DownloadItem,
  DownloadKind,
  FreeDetails,
  FreeQuery,
  FreeSource,
  LibraryStats,
  NewAnnotation,
  Page,
  ScanEvent,
  ScanReport,
  MusicLibrary,
  AutoBackup,
  BackupPreview,
  BackupSummary,
  RestoreReport,
  ReadingEntry,
  ReadingStats,
  DuplicateGroup,
  DuplicateKind,
  HealthBook,
  HealthCounts,
  ProblemKind,
  TrashReport,
  BulkEdit,
  FileOrder,
  FilesPlan,
  FilesReport,
  Shelf,
  TagEntry,
  Metadata,
  MdDetails,
  SourceResults,
  VoiceSay,
  VoiceStatus,
  FolderInfo,
  FolderService,
  MangaEngine, BiblionFolder, AuthorInfo, AuthorLookup } from './types'

export const api = {
  getRoots: () => invoke<string[]>('get_roots'),
  addRoot: (path: string) => invoke<string[]>('add_root', { path }),
  removeRoot: (path: string) => invoke<string[]>('remove_root', { path }),

  /** Folders with audiobooks; audio anywhere else is not a book. */
  getAudioRoots: () => invoke<string[]>('get_audio_roots'),
  getOnlineManga: () => invoke<boolean>('get_online_manga'),
  setOnlineManga: (on: boolean) => invoke<void>('set_online_manga', { on }),
  mangaEngine: () => invoke<MangaEngine>('manga_engine'),
  startMangaEngine: () => invoke<MangaEngine>('start_manga_engine'),
  stopMangaEngine: () => invoke<MangaEngine>('stop_manga_engine'),
  removeMangaEngine: () => invoke<MangaEngine>('remove_manga_engine'),
  mangaQuery: <T>(query: string, variables?: Record<string, unknown>) => invoke<T>('manga_query', { query, variables }),
  mangaImage: (path: string) => invoke<ArrayBuffer>('manga_image', { path }),
  biblionFolder: () => invoke<BiblionFolder>('biblion_folder'),
  chooseBiblionFolder: (path: string, bring?: boolean) => invoke<void>('choose_biblion_folder', { path, bring }),
  downloadFolderPlan: (service: FolderService) => invoke<{ count: number; bytes: number }>('download_folder_plan', { service }),
  changeDownloadFolder: (service: FolderService, path: string, bring: boolean) =>
    invoke<{ moved: number; kept: number }>('change_download_folder', { service, path, bring }),
  mangaSaved: (ids: string[]) => invoke<Record<string, BookId | null>>('manga_saved', { ids }),
  downloadFolders: () => invoke<FolderInfo[]>('download_folders'),
  setDownloadFolder: (service: FolderService, path: string) => invoke<FolderInfo[]>('set_download_folder', { service, path }),
  addAudioRoot: (path: string) => invoke<string[]>('add_audio_root', { path }),
  removeAudioRoot: (path: string) => invoke<string[]>('remove_audio_root', { path }),
  audioBook: (id: BookId) => invoke<AudioBookInfo>('audio_book', { id }),

  scan(force: boolean, onEvent: (e: ScanEvent) => void): Promise<ScanReport> {
    const channel = new Channel<ScanEvent>()
    channel.onmessage = onEvent
    return invoke<ScanReport>('scan', { force, onEvent: channel })
  },
  cancelScan: () => invoke<void>('cancel_scan'),
  isScanning: () => invoke<boolean>('is_scanning'),

  listBooks: (query: BookQuery) => invoke<Page<BookSummary>>('list_books', { query }),
  correctSearch: (text: string) => invoke<{ text: string; total: number } | null>('correct_search', { text }),
  getBook: (id: BookId) => invoke<Book>('get_book', { id }),
  embedPlan: (ids: BookId[]) => invoke<EmbedPlan>('embed_plan', { ids }),
  embedDetails(ids: BookId[], replace: boolean, onProgress: (done: number) => void): Promise<EmbedReport> {
    const channel = new Channel<number>()
    channel.onmessage = onProgress
    return invoke<EmbedReport>('embed_details', { ids, replace, onProgress: channel })
  },
  cancelEmbed: () => invoke<void>('cancel_embed'),
  updateMetadata: (id: BookId, metadata: Metadata) => invoke<void>('update_metadata', { id, metadata }),
  readImage: (path: string) => invoke<ArrayBuffer>('read_image', { path }),
  coverFromFile: (id: BookId, path: string) => invoke<string>('cover_from_file', { id, path }),

  // Online sources (refused by the backend unless turned on).
  getOnlineMetadata: () => invoke<boolean>('get_online_metadata'),
  setOnlineMetadata: (on: boolean) => invoke<void>('set_online_metadata', { on }),
  getFreeSources: () => invoke<FreeSource[]>('get_free_sources'),
  setFreeSource: (source: FreeSource, on: boolean) => invoke<FreeSource[]>('set_free_source', { source, on }),
  freeSearch: (source: FreeSource, search: FreeQuery) =>
    invoke<{ items: FreeBook[]; more: boolean }>('free_search', { source, search }),
  freeDetails: (source: FreeSource, id: string) => invoke<FreeDetails>('free_details', { source, id }),
  freeCover: (source: FreeSource, id: string) => invoke<ArrayBuffer>('free_cover', { source, id }),
  /** Downloads into the library; the book's id, or null until the next scan. */
  /** Calls back with the whole list now and at every change. */
  watchDownloads(onChange: (items: DownloadItem[]) => void): Promise<void> {
    const channel = new Channel<DownloadItem[]>()
    channel.onmessage = onChange
    return invoke<void>('watch_downloads', { onChange: channel })
  },
  addDownload: (kind: DownloadKind, id: string, title: string, total: number) => invoke<void>('add_download', { kind, id, title, total }),
  pauseDownload: (kind: DownloadKind, id: string) => invoke<void>('pause_download', { kind, id }),
  resumeDownload: (kind: DownloadKind, id: string) => invoke<void>('resume_download', { kind, id }),
  removeDownload: (kind: DownloadKind, id: string) => invoke<void>('remove_download', { kind, id }),
  clearDownloads: () => invoke<void>('clear_downloads'),
  getOnlineComics: () => invoke<boolean>('get_online_comics'),
  setOnlineComics: (on: boolean) => invoke<void>('set_online_comics', { on }),
  mdSearch: (title: string, author: string, isbn: string, comic: boolean) => invoke<SourceResults[]>('md_search', { title, author, isbn, comic }),
  /** `number`: which issue of a comic series. */
  mdDetails: (source: string, key: string, number: string | null = null) => invoke<MdDetails>('md_details', { source, key, number }),
  mdCover: (token: string) => invoke<ArrayBuffer>('md_cover', { token }),
  getOnlineAuthors: () => invoke<boolean>('get_online_authors'),
  setOnlineAuthors: (on: boolean) => invoke<void>('set_online_authors', { on }),
  authorInfo: (name: string, lang: string) => invoke<AuthorLookup>('author_info', { name, lang }),
  authorForget: (name: string, lang: string) => invoke<void>('author_forget', { name, lang }),
  authorPhoto: (name: string, lang: string) => invoke<ArrayBuffer>('author_photo', { name, lang }),
  authorNotThis: (name: string, lang: string) => invoke<void>('author_not_this', { name, lang }),
  mdApplyCover: (id: BookId, token: string) => invoke<string>('md_apply_cover', { id, token }),
  stats: () => invoke<LibraryStats>('stats'),
  listAuthors: (prefix: string | null, offset: number, limit: number) =>
    invoke<Page<AuthorEntry>>('list_authors', { prefix, offset, limit }),
  listSeries: (text: string | null, offset: number, limit: number) => invoke<Page<[string, number]>>('list_series', { text, offset, limit }),

  setFavorite: (id: BookId, favorite: boolean) => invoke<void>('set_favorite', { id, favorite }),
  listShelves: () => invoke<Shelf[]>('list_shelves'),
  createShelf: (name: string) => invoke<number>('create_shelf', { name }),
  renameShelf: (id: number, name: string) => invoke<void>('rename_shelf', { id, name }),
  deleteShelf: (id: number) => invoke<void>('delete_shelf', { id }),
  listTags: (prefix: string | null, offset: number, limit: number) =>
    invoke<Page<TagEntry>>('list_tags', { prefix, offset, limit }),
  listLanguages: () => invoke<[string, number][]>('list_languages'),
  setInShelf: (shelf: number, book: BookId, member: boolean) => invoke<void>('set_in_shelf', { shelf, book, member }),
  addToShelf: (shelf: number, books: BookId[]) => invoke<number>('add_to_shelf', { shelf, books }),
  setFavorites: (books: BookId[], favorite: boolean) => invoke<number>('set_favorites', { books, favorite }),
  setFinished: (books: BookId[], finished: boolean) => invoke<number>('set_finished', { books, finished }),
  editBooks: (ids: BookId[], edit: BulkEdit) => invoke<number>('edit_books', { ids, edit }),
  filesPlan: (order: FileOrder) => invoke<FilesPlan>('files_plan', { order }),
  filesRun(order: FileOrder, onProgress: (done: number, total: number) => void): Promise<FilesReport> {
    const channel = new Channel<[number, number]>()
    channel.onmessage = ([done, total]) => onProgress(done, total)
    return invoke<FilesReport>('files_run', { order, onProgress: channel })
  },
  filesUndo: () => invoke<FilesReport>('files_undo', { onProgress: new Channel<[number, number]>() }),
  filesCancel: () => invoke<void>('files_cancel'),
  removeFromShelf: (shelf: number, books: BookId[]) => invoke<number>('remove_from_shelf', { shelf, books }),
  bookShelves: (id: BookId) => invoke<number[]>('book_shelves', { id }),

  setProgress: (id: BookId, locator: string, percent: number, finished: boolean) =>
    invoke<void>('set_progress', { id, locator, percent, finished }),

  addAnnotation: (annotation: NewAnnotation) => invoke<number>('add_annotation', { annotation }),
  updateAnnotation: (id: number, note: string | null, color: string | null) =>
    invoke<void>('update_annotation', { id, note, color }),
  deleteAnnotation: (id: number) => invoke<void>('delete_annotation', { id }),
  bookAnnotations: (id: BookId) => invoke<Annotation[]>('book_annotations', { id }),
  listAnnotations: (query: AnnotationQuery) => invoke<Page<AnnotationEntry>>('list_annotations', { query }),
  annotationCounts: () => invoke<[number, number]>('annotation_counts'),

  comicPages: (id: BookId) => invoke<string[]>('comic_pages', { id }),
  booksWithoutCover: (format: Format, limit: number) => invoke<BookId[]>('books_without_cover', { format, limit }),
  setCover: (id: BookId, image: Uint8Array) => invoke<string>('set_cover', { id, image: Array.from(image) }),

  listDictionaries: () => invoke<DictionaryInfo[]>('list_dictionaries'),
  define: (word: string) => invoke<Definition[]>('define', { word }),
  installDictionary: (path: string) => invoke<DictionaryInfo[]>('install_dictionary', { path }),
  getOnlineDictionaries: () => invoke<boolean>('get_online_dictionaries'),
  getOnlineCatalogs: () => invoke<boolean>('get_online_catalogs'),
  setOnlineCatalogs: (on: boolean) => invoke<void>('set_online_catalogs', { on }),
  listCatalogs: () => invoke<CatalogInfo[]>('list_catalogs'),
  addCatalog: (name: string, url: string, user: string | null, password: string | null) => invoke<CatalogInfo>('add_catalog', { name, url, user, password }),
  removeCatalog: (id: string) => invoke<CatalogInfo[]>('remove_catalog', { id }),
  catalogFeed: (id: string, url: string) => invoke<CatalogFeed>('catalog_feed', { id, url }),
  catalogCover: (id: string, url: string) => invoke<ArrayBuffer>('catalog_cover', { id, url }),
  catalogHave: (wanted: CatalogWanted[]) => invoke<(BookId | null)[]>('catalog_have', { wanted }),
  openFolder: (path: string) => invoke<void>('open_folder', { path }),
  updateHow: () => invoke<UpdateHow>('update_how'),
  updateCheck: (lang: string) => invoke<UpdateFound | null>('update_check', { lang }),
  updateInstall: (onProgress: (done: number, total: number | null) => void) => {
    const progress = new Channel<{ done: number; total: number | null }>()
    progress.onmessage = (p) => onProgress(p.done, p.total)
    return invoke<void>('update_install', { progress })
  },
  updateRestart: () => invoke<void>('update_restart'),
  getCheckUpdates: () => invoke<boolean>('get_check_updates'),
  setCheckUpdates: (on: boolean) => invoke<void>('set_check_updates', { on }),
  getOnlineVoices: () => invoke<boolean>('get_online_voices'),
  setOnlineVoices: (on: boolean) => invoke<void>('set_online_voices', { on }),
  setOnlineDictionaries: (on: boolean) => invoke<void>('set_online_dictionaries', { on }),
  dictionaryOffers: () => invoke<DictionaryOffers>('dictionary_offers'),
  voiceStatus: () => invoke<VoiceStatus[]>('voice_status'),
  removeVoice: (id: string) => invoke<VoiceStatus[]>('remove_voice', { id }),
  /** One sentence as sound: 16-bit samples, one channel, 44.1 kHz. */
  voiceSay: (pack: string, say: VoiceSay) => invoke<ArrayBuffer>('voice_say', { pack, say }),
  voiceCancel: () => invoke<void>('voice_cancel'),
  voiceStop: () => invoke<void>('voice_stop'),
  removeDictionary: (id: string) => invoke<DictionaryInfo[]>('remove_dictionary', { id }),

  analyzeBook: (id: BookId) => invoke<BookStats>('analyze_book', { id }),
  getUiSettings: () => invoke<unknown>('get_ui_settings'),
  getAmbienceSettings: () => invoke<unknown>('get_ambience_settings'),
  getWatchFolders: () => invoke<boolean>('get_watch_folders'),
  getMusic: () => invoke<MusicLibrary>('get_music'),
  /** Some seconds of a track, for `songs.ts`. */
  musicPiece: (track: number, from: number, seconds: number) => invoke<ArrayBuffer>('music_piece', { track, from, seconds }),
  musicClose: () => invoke<void>('music_close'),
  /** The notes of an instrument of the ambience. */
  instrument: (name: string) => invoke<ArrayBuffer>('instrument', { name }),
  /** Sets (or with null forgets) the music folder; returns its tracks. */
  setMusicFolder: (path: string | null) => invoke<MusicLibrary>('set_music_folder', { path }),
  exportBackup: (path: string) => invoke<BackupSummary>('export_backup', { path }),
  inspectBackup: (path: string) => invoke<BackupPreview>('inspect_backup', { path }),
  /** Merges a backup into the library; `settings` also restores preferences. */
  restoreBackup: (path: string, settings: boolean) => invoke<RestoreReport>('restore_backup', { path, settings }),
  listAutoBackups: () => invoke<AutoBackup[]>('list_auto_backups'),
  backupsDir: () => invoke<string>('backups_dir'),
  getAutoBackup: () => invoke<boolean>('get_auto_backup'),
  setAutoBackup: (on: boolean) => invoke<void>('set_auto_backup', { on }),
  saveTextFile: (path: string, contents: string) => invoke<void>('save_text_file', { path, contents }),
  logReading: (id: BookId, day: string, seconds: number, pages: number) => invoke<void>('log_reading', { id, day, seconds, pages }),
  readingEntries: (from: string, to: string) => invoke<ReadingEntry[]>('reading_entries', { from, to }),
  setReading: (id: BookId, day: string, seconds: number, pages: number) => invoke<void>('set_reading', { id, day, seconds, pages }),
  readingStats: (from: string, to: string, finishedFrom: number, finishedTo: number) =>
    invoke<ReadingStats>('reading_stats', { from, to, finishedFrom, finishedTo }),
  duplicates: (kind: DuplicateKind) => invoke<DuplicateGroup[]>('duplicates', { kind }),
  healthCounts: () => invoke<HealthCounts>('health_counts'),
  problemBooks: (kind: ProblemKind, offset: number, limit: number) => invoke<Page<HealthBook>>('problem_books', { kind, offset, limit }),
  /** Takes books out of the library; files stay on disk. */
  forgetBooks: (ids: BookId[]) => invoke<number>('forget_books', { ids }),
  forgetMissing: () => invoke<number>('forget_missing'),
  /** Moves the files to the system trash and takes the books out. */
  trashBooks: (ids: BookId[]) => invoke<TrashReport>('trash_books', { ids }),
  /** Reads the files again; without ids, every unreadable book. */
  rereadBooks: (ids?: BookId[]) => invoke<ScanReport>('reread_books', { ids: ids ?? null }),
  setWatchFolders: (on: boolean) => invoke<void>('set_watch_folders', { on }),
  /** Called after the backend rescanned watched folders that changed. */
  onLibraryChanged: (cb: (report: ScanReport) => void) => listen<ScanReport>('library-changed', (e) => cb(e.payload)),
  setAmbienceSettings: (value: object) => invoke<void>('set_ambience_settings', { value }),
  setUiSettings: (value: object) => invoke<void>('set_ui_settings', { value }),
  dataDir: () => invoke<string>('data_dir'),

  getReaderSettings: () => invoke<unknown>('get_reader_settings'),
  setReaderSettings: (value: object) => invoke<void>('set_reader_settings', { value }),
}

/** URL of a cover thumbnail, served from disk by the `thumb://` scheme. */
export const thumbUrl = (coverKey: string) => convertFileSrc(coverKey, 'thumb')

/** URL of one page image of a comic, served by the `comic://` scheme. */
export const comicPageUrl = (id: BookId, page: number, attempt = 0) => convertFileSrc(`${id}/${page}`, 'comic') + (attempt ? `?again=${attempt}` : '')

/** URL of a book file, served by the `book://` scheme. */
export const bookUrl = (id: BookId) => convertFileSrc(String(id), 'book')

// Parts of messages of the backend: the name of a place, a reason.
export const BACKEND_PARTS = [
  msg('The catalog'),
  msg('it speaks OPDS 2, which Biblion cannot read yet'),
  msg('this address is a web page, not an OPDS catalog'),
  msg('this is not an OPDS catalog'),
  msg('a page on another server'),
  msg('not a web address'),
]

/** How this copy updates: by itself, with the system's password, or only by hand. */
export type UpdateHow = 'itself' | 'password' | 'manual'

export interface UpdateFound {
  version: string
  current: string
  date: number | null
  notes: string | null
  /** The new version's changelog, in the language asked. */
  changes: string | null
  how: UpdateHow
}

// Messages of the backend that carry a name, a path or a system error.
const BACKEND = [
  msg('Choose a folder'),
  msg('The file is not there. If it is on a drive, connect it and try again; to forget books whose files are gone, use Library health in Settings → Library.'),
  msg('Could not look for a new version: {reason}'),
  msg('Biblion could not reach GitHub. Check the connection and try again.'),
  msg('The download was cut. Check the connection and try again.'),
  msg('The system did not install the new version. Without the password, Biblion stays as it is.'),
  msg('This copy of Biblion cannot update itself; download the new version from its page'),
  msg('Look for a new version first'),
  msg('The new version was not installed: {reason}'),
  msg('That folder does not exist'),
  msg('That folder is already in your library, so the copies would show up as duplicates. Move the books instead, or choose a folder outside.'),
  msg('Biblion would lose sight of the books there. Choose a folder inside your library, or add that one first in Settings → Library.'),
  msg('There is not enough free space in that folder'),
  msg('Other files are being moved or copied'),
  msg('There is already a file with that name'),
  msg('Cannot open folder {path}: {reason}'),
  msg('Cannot open {path}: {reason}'),
  msg('Cannot read {path}: {reason}'),
  msg('{path} is not a folder'),
  msg('{path} is already part of the library ({folder})'),
  msg('Cannot save the backup: {reason}'),
  msg('Cannot save the file: {reason}'),
  msg('Cannot save the book: {reason}'),
  msg('The folder {path} is not available'),
  msg('Choose where these downloads go, in Settings → Library'),
  msg('The manga engine is not downloaded yet'),
  msg('The manga engine could not start: {reason}'),
  msg('The manga engine stopped while starting: {reason}'),
  msg('The manga engine was damaged, so Biblion downloads it again'),
  msg('Author photos and biographies are turned off in Settings'),
  msg('The manga engine took too long to start'),
  msg('The manga engine was stopped'),
  msg('Manga is turned off in Settings'),
  msg('Choose a whole folder path'),
  msg('Choose a folder of its own, not the whole drive or your home folder'),
  msg('There is not enough free space in {path} ({reason} more needed)'),
  msg('Choose or make a folder of its own for Biblion, not the whole drive or your home folder'),
  msg('Biblion cannot write in {path}: {reason}'),
  msg("Biblion's data could not be moved to {path}: {reason}"),
  msg('This site checks for robots (Cloudflare), and the manga engine cannot pass that check'),
  msg('The site answered with an error ({reason})'),
  msg('The site took too long to answer'),
  msg('The site could not be reached'),
  msg('The manga engine could not do that'),
  msg('That address is not a list of extensions'),
  msg('The manga engine did not answer: {reason}'),
  msg('Cannot remove the manga engine: {reason}'),
  msg('Biblion keeps its own data there; choose another folder'),
  msg('Cannot make the folder {path}: {reason}'),
  msg('Could not reach {site}: {reason}'),
  msg('{site} has nothing for this book'),
  msg('{site} asks to slow down. Try again in a minute.'),
  msg('{site} answers only 30 searches an hour. Try again later.'),
  msg('{site} answered with an error ({code})'),
  msg('{site} sent something unexpected: {reason}'),
  msg('Another dictionary is being downloaded'),
  msg('The voices are already being downloaded'),
  msg('The voices are not downloaded yet'),
  msg('Cannot save the voices: {reason}'),
  msg('Cannot remove the voices: {reason}'),
  msg('the voice files are damaged: {reason}'),
  msg('the voice failed: {reason}'),
  msg('Other files are being written'),
  msg('corrupt or invalid file ({format}): {reason}'),
  msg('I/O error at {path}: {reason}'),
  msg('Downloading dictionaries is turned off in Settings'),
  msg('Downloading voices is turned off in Settings'),
  msg('This file is too big to be a Biblion backup.'),
  msg('This is not a Biblion backup.'),
  msg('This backup comes from a newer Biblion. Update the app to restore it.'),
  msg('{site} did not accept the user or password'),
  msg('Catalogs are turned off in Settings'),
  msg('This catalog is no longer here'),
  msg('This is not a web address'),
  msg('Use https: plain http is only allowed for a server on your own network'),
  msg('Put the user and password in their own fields'),
  msg('Biblion cannot open this kind of file'),
].map((text) => ({
  text,
  pattern: new RegExp(`^${text.replace(/[.()]/g, '\\$&').replace(/\{(\w+)\}/g, '(?<$1>.+?)')}$`, 's'),
}))

/** A message of the backend, in the language of the app when it is known. */
export function backendText(message: string): string {
  for (const { text, pattern } of BACKEND) {
    const found = pattern.exec(message)
    // Names and reasons the backend gives in English, when they are known.
    if (found) return tr(text, Object.fromEntries(Object.entries(found.groups ?? {}).map(([k, v]) => [k, k === 'site' || k === 'reason' ? tr(v) : v])))
  }
  return tr(message)
}

/** Readable message for anything a command (or the runtime) may throw. */
export function errorMessage(e: unknown): string {
  if (typeof e === 'string') return backendText(e)
  if (e && typeof e === 'object' && 'message' in e) return backendText(String((e as CmdError).message))
  return tr('Unexpected error')
}

export const isCancelled = (e: unknown) =>
  !!e && typeof e === 'object' && (e as CmdError).code === 'cancelled'
