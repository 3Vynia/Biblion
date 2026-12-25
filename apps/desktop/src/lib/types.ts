// Mirrors the serde types in crates/biblion-core/src/model.rs and scanner.rs.

export type BookId = number

export type Format = 'epub' | 'pdf' | 'cbz' | 'cbr' | 'mobi' | 'azw3' | 'fb2' | 'txt' | 'docx' | 'odt' | 'rtf' | 'djvu' | 'cb7' | 'cbt' | 'audio'

export type Media = 'books' | 'audiobooks'

export type SortBy = 'title' | 'author' | 'series' | 'added_desc' | 'recently_read' | 'relevance'

export interface BookQuery {
  text?: string | null
  author_id?: number | null
  series?: string | null
  tag?: string | null
  shelf_id?: number | null
  format?: Format | null
  /** Only books to read, or only audiobooks. */
  media?: Media | null
  favorites_only?: boolean
  reading_only?: boolean
  finished_only?: boolean
  language?: string | null
  include_missing?: boolean
  sort?: SortBy
  offset: number
  limit: number
}

export interface Page<T> {
  items: T[]
  total: number
  offset: number
}

export interface BookSummary {
  id: BookId
  title: string
  authors: string[]
  series: string | null
  series_index: number | null
  format: Format
  has_cover: boolean
  cover_key: string | null
  progress: number | null
  favorite: boolean
}

/** A change for many books: what is left out stays as each one has it. */
export interface BulkEdit {
  authors?: string[]
  /** An empty text takes them out of their series. */
  series?: string
  number_from?: number
  language?: string
  publisher?: string
  add_tags?: string[]
  remove_tags?: string[]
}

export type FileTask = 'copy' | 'move' | 'rename'

export interface FileOrder {
  task: FileTask
  books: BookId[]
  folder: string | null
  naming: 'keep' | 'title_author' | 'author_title' | 'series_title'
  layout: 'none' | 'author' | 'author_series'
}

export interface FilesPlan {
  /** The first ones; `total` counts them all. */
  steps: { id: BookId; from: string; to: string }[]
  total: number
  bytes: number
  /** Already as they should be. */
  same: number
  missing: number
}

export interface FilesReport {
  done: number
  failed: [string, string][]
  cancelled: boolean
}

export interface Metadata {
  title: string | null
  authors: string[]
  series: string | null
  series_index: number | null
  publisher: string | null
  language: string | null
  isbn: string | null
  published: string | null
  description: string | null
  tags: string[]
  page_count: number | null
  subtitle?: string | null
  contributors?: { name: string; role: string }[]
  identifiers?: { scheme: string; value: string }[]
  rights?: string | null
  source?: string | null
  modified?: string | null
  format_version?: string | null
}

/** What writing details into files would do (Library::embed_plan). */
export interface EmbedPlan {
  write: number
  copy: number
  copy_bytes: number
  skipped: number
}

export interface EmbedReport {
  written: number
  copied: number
  converted: number
  /** Title and reason. */
  failed: [string, string][]
  cancelled: boolean
}

export interface BookStats {
  words: number
  characters: number
  chapters: number
  images: number
  reading_minutes: number
}

export interface ReadingProgress {
  locator: string
  percent: number
  updated_at: number
  finished: boolean
}

export interface Book {
  id: BookId
  path: string
  format: Format
  size: number
  fingerprint: string
  metadata: Metadata
  has_cover: boolean
  cover_key: string | null
  added_at: number
  updated_at: number
  missing: boolean
  favorite: boolean
  rating: number | null
  progress: ReadingProgress | null
}

export interface AuthorEntry {
  id: number
  name: string
  book_count: number
}

export interface TagEntry {
  id: number
  name: string
  book_count: number
}

export interface Shelf {
  id: number
  name: string
  book_count: number
}

export interface LibraryStats {
  books: number
  missing: number
  authors: number
  series: number
  with_cover: number
  total_bytes: number
  by_format: [Format, number][]
}

export interface ScanReport {
  found: number
  unchanged: number
  added: number
  updated: number
  missing: number
  errors: number
  covers: number
  elapsed_ms: number
  error_samples: [string, string][]
}

export type ScanEvent =
  | { kind: 'walking'; found: number }
  | { kind: 'processing'; done: number; total: number }
  | { kind: 'finished'; report: ScanReport }

/** Error returned by every command (see src-tauri/src/commands.rs). */
export interface CmdError {
  code: string
  message: string
}

export type AnnotationKind = 'highlight' | 'bookmark'

/** An audiobook: chapters as stretches of its files, and the files' addresses. */
export interface AudioBookInfo {
  files: number
  chapters: { title: string; file: number; start: number; seconds: number }[]
  seconds: number
  urls: string[]
}

export interface Annotation {
  id: number
  book_id: BookId
  kind: AnnotationKind
  /** EPUB CFI (range for highlights, point for bookmarks). */
  locator: string
  text: string
  note: string | null
  color: string | null
  chapter: string | null
  percent: number
  created_at: number
  updated_at: number
}

export type NewAnnotation = Omit<Annotation, 'id' | 'created_at' | 'updated_at'>

export interface AnnotationQuery {
  book_id?: BookId | null
  kind?: AnnotationKind | null
  color?: string | null
  text?: string | null
  offset: number
  limit: number
}

export interface AnnotationEntry {
  annotation: Annotation
  book_title: string
  book_authors: string[]
  cover_key: string | null
  format: Format
}

export interface DictionaryInfo {
  /** Path of the .ifo inside the dictionaries folder. */
  id: string
  name: string
  word_count: number
  /** Credits and licence, as its authors wrote them. May be markup. */
  about: string | null
}

/** A dictionary FreeDict offers (apps/desktop/src-tauri/src/freedict.rs). */
export interface DictionaryOffers {
  offers: DictionaryOffer[]
  /** Why one of the sources is not in the list. */
  failed: string | null
}

export interface DictionaryOffer {
  id: string
  source: string
  /** How the folders it is installed in start. */
  folder: string
  /** What its source calls the first language. */
  name: string | null
  /** Language codes, of two or three letters. */
  from: string
  to: string
  words: number
  size: number
  edition: string
  licence: string | null
}

export interface Definition {
  dictionary: string
  word: string
  body: string
  /** Body is HTML-like markup; it is always shown as plain text. */
  markup: boolean
}

// ── Library health (crates/biblion-core/src/health.rs) ──

export type DuplicateKind = 'identical' | 'same_book'
export type ProblemKind = 'unreadable' | 'missing'

export interface HealthBook {
  id: BookId
  title: string
  authors: string[]
  format: Format
  cover_key: string | null
  path: string
  size: number
  added_at: number
  progress: number | null
  annotations: number
  favorite: boolean
  error: string | null
  missing: boolean
}

export interface DuplicateGroup {
  kind: DuplicateKind
  books: HealthBook[]
  /** Bytes freed by keeping one file. */
  wasted: number
}

export interface HealthCounts {
  unreadable: number
  missing: number
}

export interface TrashReport {
  removed: number
  /** [path, reason] */
  failed: [string, string][]
  /** Books left in the library, as their files were not moved. */
  kept: BookId[]
}

// ── Reading statistics (crates/biblion-core/src/stats.rs) ──

export interface DayReading {
  /** Local date, YYYY-MM-DD. */
  day: string
  seconds: number
  pages: number
}

/** One book on one day. */
export interface ReadingEntry {
  book: BookSummary
  day: string
  seconds: number
  pages: number
}

export interface ReadingStats {
  days: DayReading[]
  finished: { book: BookSummary; finished_at: number }[]
  top_books: { book: BookSummary; seconds: number }[]
  top_authors: { name: string; seconds: number }[]
  books_read: number
}

// ── Backups (src-tauri/src/backup.rs, crates/biblion-core/src/backup.rs) ──

export interface BackupSummary {
  path: string
  created_at: number
  size: number
  books: number
  progress: number
  annotations: number
  shelves: number
  reading_days: number
}

export interface RestoreReport {
  books: number
  matched: number
  progress: number
  annotations: number
  shelves_created: number
  shelf_books: number
  marks: number
  reading_days: number
  /** Books whose edited details (and chosen covers) come back. */
  edits?: number
  missing_samples: string[]
}

export interface BackupPreview {
  created_at: number
  app_version: string
  has_settings: boolean
  report: RestoreReport
}

export interface AutoBackup {
  path: string
  created_at: number
  size: number
}

// ── Music folder (src-tauri/src/music.rs) ──

export interface Track {
  /** Position in the backend's listing. */
  index: number
  /** Where an <audio> element plays it from. */
  url: string
  title: string
  /** Sub-folder (an album, usually), relative to the music folder. */
  folder: string
}

export interface MusicLibrary {
  folder: string | null
  tracks: Track[]
}

/** A book found online, by any source (Open Library, AniList…). */
export interface MdCandidate {
  source: 'openlibrary' | 'anilist' | 'gcd' | string
  key: string
  /** "Manga", "Manhwa", "Light novel"… when the source says. */
  kind: string | null
  title: string
  subtitle: string | null
  alt_titles: string[]
  authors: string[]
  year: number | null
  publishers: string[]
  isbn: string | null
  /** Token for `api.mdCover`. */
  cover: string | null
  languages: string[]
  pages: number | null
  editions: number
  volumes: number | null
  /** A comic series: how many issues it has. */
  issues?: number | null
  subjects: string[]
  description: string | null
  url: string | null
}

export type FreeSource = 'gutenberg' | 'librivox'

/** A free book or audiobook found online. */
export interface FreeBook {
  id: string
  title: string
  authors: string[]
  language: string | null
  /** Seconds, for audiobooks. */
  duration: number | null
}

export type FreeTopic = 'adventure' | 'mystery' | 'horror' | 'scifi' | 'fantasy' | 'romance' | 'humor' | 'stories' | 'children' | 'poetry' | 'drama' | 'history' | 'philosophy'

export interface FreeQuery {
  text: string
  language: string
  topic: FreeTopic | null
  sort: 'popular' | 'newest' | 'title'
  page: number
}

export interface FreeDetails {
  id: string
  title: string
  authors: string[]
  description: string | null
  languages: string[]
  subjects: string[]
  rights: string | null
  url: string
  /** Bytes to download. */
  size: number
  /** Files to download; 0 when Biblion can open none. */
  parts: number
  /** Where it goes, or null while there is no folder for it. */
  path: string | null
  /** The book, when it is already in the library. */
  owned: BookId | null
}

export interface MdDetails {
  description: string | null
  subjects: string[]
  /** For one issue of a comic: its own story, people and date. */
  subtitle?: string | null
  authors?: string[]
  published?: string | null
}

/** One source's answer to a search. */
export interface SourceResults {
  source: string
  label: string
  candidates: MdCandidate[]
  error: string | null
}

/** The files of the voices that read aloud. */
export interface VoiceStatus {
  id: string
  installed: boolean
  /** Bytes of the whole download, and how many are here already. */
  size: number
  done: number
}

export interface VoiceSay {
  text: string
  lang: string
  voice: string
  steps: number
  speed: number
}

export type DownloadKind = FreeSource | 'dictionary' | 'voice' | 'catalog' | 'suwayomi' | 'manga'

/** The manga engine (Suwayomi) and how it is. */
export interface MangaEngine {
  /** This system has a Java to download (Linux and Windows on x64). */
  offered: boolean
  installed: boolean
  version: string
  size: number
  run: 'stopped' | 'starting' | 'running'
  error: string | null
}

/** A list of manga extensions that the user added, by its address. */
export interface MangaList {
  name: string
  indexUrl: string
}

export interface MangaExtension {
  pkgName: string
  name: string
  lang: string
  isNsfw: boolean
  isInstalled: boolean
  hasUpdate: boolean
  iconUrl: string
  versionName: string
}

export interface MangaSource {
  id: string
  name: string
  lang: string
  displayName: string
  iconUrl: string
  isNsfw: boolean
  supportsLatest?: boolean
}

export interface MangaFound {
  id: number
  title: string
  thumbnailUrl: string | null
  author: string | null
}

export interface MangaDetails extends MangaFound {
  artist: string | null
  description: string | null
  genre: string[]
  status: string
  source: { displayName: string } | null
}

export interface MangaChapter {
  id: number
  name: string
  chapterNumber: number
  scanlator: string | null
  uploadDate: string
}

/** A source's own filter, as its extension describes it. */
export type MangaFilter =
  | { kind: 'header' | 'separator'; name: string }
  | { kind: 'select'; name: string; values: string[]; default: number }
  | { kind: 'text'; name: string; default: string }
  | { kind: 'check'; name: string; default: boolean }
  | { kind: 'tri'; name: string; default: TriState }
  | { kind: 'sort'; name: string; values: string[]; default: { index: number; ascending: boolean } | null }
  | { kind: 'group'; name: string; filters: MangaFilter[] }

export type TriState = 'IGNORE' | 'INCLUDE' | 'EXCLUDE'

/** The folder Biblion keeps everything in, once chosen. */
export interface BiblionFolder {
  folder: string | null
  suggested: string
  data: string
  trouble: string | null
}

/** A download service with a folder of its own. */
export type FolderService = 'gutenberg' | 'librivox' | 'catalog' | 'manga'

export interface FolderInfo {
  service: FolderService
  folder: string | null
  /** There and reachable (a drive can be unplugged). */
  available: boolean
  /** Where earlier downloads already are, or a new folder. */
  suggested: string
}

/** An OPDS catalog the user added. Its password never comes back. */
export interface CatalogInfo {
  id: string
  name: string
  url: string
  user: string | null
}

export interface CatalogFile {
  url: string
  /** "epub", "pdf", "cbz"… */
  format: string
  size: number | null
}

export interface CatalogEntry {
  title: string
  authors: string[]
  summary: string | null
  language: string | null
  published: string | null
  /** Another page of the catalog: a shelf, an author, a series. */
  link: string | null
  cover: string | null
  files: CatalogFile[]
  /** Formats offered that Biblion cannot open. */
  others: number
}

export interface CatalogFeed {
  url: string
  title: string
  entries: CatalogEntry[]
  next: string | null
  /** Where to search, with {searchTerms} for the words. */
  search: string | null
}

/** One book of a catalog to download; its id in the list of downloads. */
export interface CatalogWanted {
  catalog: string
  url: string
  format: string
  title: string
  author: string | null
}

/** One of the list of downloads. */
export interface DownloadItem {
  kind: DownloadKind
  id: string
  title: string
  done: number
  /** 0 when unknown. */
  total: number
  /** `waiting`: the connection failed, and it tries again on its own. */
  state: 'queued' | 'running' | 'waiting' | 'paused' | 'failed' | 'done'
  error: string | null
  /** The book that came of it. */
  book: BookId | null
}

/** Who an author is, from Wikidata, Wikipedia and Commons. */
export interface AuthorInfo {
  source: 'wikipedia' | 'anilist'
  name: string
  tagline: string | null
  born: number | null
  died: number | null
  birthplace: string | null
  country: string | null
  summary: string | null
  article: string | null
  photo: boolean
  photo_author: string | null
  photo_licence: string | null
  photo_page: string | null
  wikidata: string
}

/** The person found, or nobody, or that the user said it was someone else. */
export interface AuthorLookup {
  found: AuthorInfo | null
  refused: boolean
}
