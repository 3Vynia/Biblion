// In-memory imitation of the Tauri commands in src-tauri/src/commands.rs.
// Filters and sort orders follow crates/biblion-core/src/db.rs.
import type {
  Annotation,
  AnnotationQuery,
  Book,
  BookQuery,
  BookSummary,
  DownloadItem,
  DuplicateGroup,
  DuplicateKind,
  Format,
  HealthBook,
  Metadata,
  NewAnnotation,
  MdCandidate,
  SourceResults,
  Shelf,
} from '../src/lib/types'

const FORMATS: Format[] = ['epub', 'epub', 'epub', 'pdf', 'mobi', 'azw3', 'cbz', 'cbr']
const WORDS = ['Abyss', 'Garden', 'Storm', 'River', 'Night', 'Island', 'Wolf', 'Silence', 'Border', 'Mirror', 'Labyrinth', 'Salt']

// `?showcase` fills the library with well-known books, for screenshots.
/** As the real library: any case, accents aside, anywhere in the name. */
const fold = (s: string) => s.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '')
const named = (name: string, text: string | null) => fold(name).includes(fold((text ?? '').trim()))
const starts = (name: string, text: string | null) => fold(name).startsWith(fold((text ?? '').trim()))

export const SHOWCASE = typeof location !== 'undefined' && new URLSearchParams(location.search).has('showcase')
type Pick = [title: string, author: string, series: string | null, index: number | null, tags: string[], format: Format]
const CLASSICS: Pick[] = [
  ['Neuromancer', 'William Gibson', 'Sprawl', 1, ['Science Fiction', 'Cyberpunk'], 'epub'],
  ['Count Zero', 'William Gibson', 'Sprawl', 2, ['Science Fiction', 'Cyberpunk'], 'epub'],
  ['Mona Lisa Overdrive', 'William Gibson', 'Sprawl', 3, ['Science Fiction', 'Cyberpunk'], 'epub'],
  ['The Little Prince', 'Antoine de Saint-Exupéry', null, null, ['Classics', 'Fable'], 'epub'],
  ['Dune', 'Frank Herbert', 'Dune', 1, ['Science Fiction'], 'epub'],
  ['Dune Messiah', 'Frank Herbert', 'Dune', 2, ['Science Fiction'], 'epub'],
  ['Children of Dune', 'Frank Herbert', 'Dune', 3, ['Science Fiction'], 'epub'],
  ['Frankenstein', 'Mary Shelley', null, null, ['Classics', 'Horror'], 'epub'],
  ['Pride and Prejudice', 'Jane Austen', null, null, ['Classics', 'Romance'], 'epub'],
  ['Moby-Dick', 'Herman Melville', null, null, ['Classics', 'Adventure'], 'epub'],
  ['The Hobbit', 'J. R. R. Tolkien', 'Middle-earth', 1, ['Fantasy'], 'epub'],
  ['The Fellowship of the Ring', 'J. R. R. Tolkien', 'Middle-earth', 2, ['Fantasy'], 'epub'],
  ['The Two Towers', 'J. R. R. Tolkien', 'Middle-earth', 3, ['Fantasy'], 'epub'],
  ['The Return of the King', 'J. R. R. Tolkien', 'Middle-earth', 4, ['Fantasy'], 'epub'],
  ['Nineteen Eighty-Four', 'George Orwell', null, null, ['Classics', 'Dystopia'], 'epub'],
  ['Brave New World', 'Aldous Huxley', null, null, ['Classics', 'Dystopia'], 'mobi'],
  ['Fahrenheit 451', 'Ray Bradbury', null, null, ['Science Fiction', 'Dystopia'], 'epub'],
  ['The Martian Chronicles', 'Ray Bradbury', null, null, ['Science Fiction'], 'azw3'],
  ['Foundation', 'Isaac Asimov', 'Foundation', 1, ['Science Fiction'], 'epub'],
  ['Foundation and Empire', 'Isaac Asimov', 'Foundation', 2, ['Science Fiction'], 'epub'],
  ['Second Foundation', 'Isaac Asimov', 'Foundation', 3, ['Science Fiction'], 'epub'],
  ['A Wizard of Earthsea', 'Ursula K. Le Guin', 'Earthsea', 1, ['Fantasy'], 'epub'],
  ['The Tombs of Atuan', 'Ursula K. Le Guin', 'Earthsea', 2, ['Fantasy'], 'epub'],
  ['The Left Hand of Darkness', 'Ursula K. Le Guin', 'Hainish Cycle', 4, ['Science Fiction'], 'epub'],
  ['The Dispossessed', 'Ursula K. Le Guin', 'Hainish Cycle', 5, ['Science Fiction'], 'epub'],
  ['Snow Crash', 'Neal Stephenson', null, null, ['Science Fiction', 'Cyberpunk'], 'epub'],
  ['Do Androids Dream of Electric Sheep?', 'Philip K. Dick', null, null, ['Science Fiction'], 'epub'],
  ['Solaris', 'Stanisław Lem', null, null, ['Science Fiction'], 'pdf'],
  ['Hyperion', 'Dan Simmons', 'Hyperion Cantos', 1, ['Science Fiction'], 'epub'],
  ['The Fall of Hyperion', 'Dan Simmons', 'Hyperion Cantos', 2, ['Science Fiction'], 'epub'],
  ['Dracula', 'Bram Stoker', null, null, ['Classics', 'Horror'], 'epub'],
  ['The Picture of Dorian Gray', 'Oscar Wilde', null, null, ['Classics'], 'epub'],
  ["Alice's Adventures in Wonderland", 'Lewis Carroll', null, null, ['Classics', 'Fantasy'], 'epub'],
  ['Jane Eyre', 'Charlotte Brontë', null, null, ['Classics', 'Romance'], 'epub'],
  ['Wuthering Heights', 'Emily Brontë', null, null, ['Classics', 'Romance'], 'epub'],
  ['The Count of Monte Cristo', 'Alexandre Dumas', null, null, ['Classics', 'Adventure'], 'epub'],
  ['Crime and Punishment', 'Fyodor Dostoevsky', null, null, ['Classics'], 'epub'],
  ['War and Peace', 'Leo Tolstoy', null, null, ['Classics', 'History'], 'pdf'],
  ['The Great Gatsby', 'F. Scott Fitzgerald', null, null, ['Classics'], 'epub'],
  ['Treasure Island', 'Robert Louis Stevenson', null, null, ['Classics', 'Adventure'], 'epub'],
  ['The Time Machine', 'H. G. Wells', null, null, ['Classics', 'Science Fiction'], 'epub'],
  ['The War of the Worlds', 'H. G. Wells', null, null, ['Classics', 'Science Fiction'], 'epub'],
  ['Kindred', 'Octavia E. Butler', null, null, ['Science Fiction'], 'epub'],
  ['Parable of the Sower', 'Octavia E. Butler', 'Earthseed', 1, ['Science Fiction'], 'epub'],
  ['The Name of the Wind', 'Patrick Rothfuss', 'The Kingkiller Chronicle', 1, ['Fantasy'], 'epub'],
  ['Watchmen', 'Alan Moore', null, null, ['Comics'], 'cbz'],
  ['Saga, Volume 1', 'Brian K. Vaughan', 'Saga', 1, ['Comics', 'Science Fiction'], 'cbz'],
  ['Akira, Volume 1', 'Katsuhiro Otomo', 'Akira', 1, ['Manga', 'Cyberpunk'], 'cbr'],
]
// Short descriptions, written for the showcase.
const ABOUT: Record<string, string> = {
  Dune: 'On the desert planet Arrakis, the only source of the most precious substance in the universe, young Paul Atreides is drawn into a war between great houses, an emperor and the people of the sand.',
  Neuromancer: 'A burned-out hacker is hired for one last job in a world of orbiting cities and artificial intelligences, in the novel that gave cyberspace its name.',
  Frankenstein: 'A young scientist gives life to a creature made from the dead, and spends the rest of his days fleeing what he has made.',
  'The Little Prince': 'A pilot stranded in the Sahara meets a small prince from a faraway asteroid, who tells him about a rose, a fox and the grown-ups he met on his travels.',
  'The Hobbit': 'Bilbo Baggins, who is very fond of his home and his meals, is swept off on a quest for a treasure guarded by a dragon.',
  Foundation: 'As a galactic empire begins to fall, a mathematician plans how to shorten the dark age that will follow it.',
  'Pride and Prejudice': 'Elizabeth Bennet and Mr Darcy misjudge each other at first sight, and slowly learn to see each other better.',
  Dracula: 'Through letters and diaries, a group of friends follow an ancient count from Transylvania to England, and back again.',
}
const YEARS: Record<string, number> = {
  Neuromancer: 1984, 'Count Zero': 1986, 'Mona Lisa Overdrive': 1988, 'The Little Prince': 1943, Dune: 1965, 'Dune Messiah': 1969,
  'Children of Dune': 1976, Frankenstein: 1818, 'Pride and Prejudice': 1813, 'Moby-Dick': 1851, 'The Hobbit': 1937,
  'The Fellowship of the Ring': 1954, 'The Two Towers': 1954, 'The Return of the King': 1955, 'Nineteen Eighty-Four': 1949,
  'Brave New World': 1932, 'Fahrenheit 451': 1953, Foundation: 1951, 'Foundation and Empire': 1952, 'Second Foundation': 1953,
  'A Wizard of Earthsea': 1968, Dracula: 1897, 'Snow Crash': 1992, Hyperion: 1989, Solaris: 1961,
}

const AUTHORS = SHOWCASE
  ? [...new Set(CLASSICS.map((c) => c.at(1) as string))]
  : ['Ana Paz', 'Bruno Rulfo', 'Clara Neruda', 'David Le Guin', 'Elena Borges', 'Félix Mistral', 'Gema Cortázar']
const NOW = 1_800_000_000

interface Row extends BookSummary {
  added_at: number
  read_at: number | null
  finished: boolean
  tags: string[]
  language: string
}

const SUBJECTS = ['Science Fiction', 'History', 'Poetry', 'Fantasy', 'Mystery', 'Philosophy']
const LANGUAGES = ['en', 'en', 'es', 'fr', 'de']

const READING_NOW = new Set([0, 4, 10, 18, 28, 46])
const FINISHED = new Set([3, 7, 8, 14, 21, 30, 33])
const rows: Row[] = SHOWCASE
  ? CLASSICS.map(([title, author, series, index, tags, format], i) => ({
      id: i + 1,
      title,
      authors: [author],
      series,
      series_index: index,
      format,
      has_cover: false,
      cover_key: null,
      progress: FINISHED.has(i) ? 1 : READING_NOW.has(i) ? [0.62, 0.34, 0.81, 0.12, 0.47, 0.25][[...READING_NOW].indexOf(i)] : null,
      favorite: [3, 4, 8, 21, 46].includes(i),
      added_at: NOW - i * 86400,
      read_at: READING_NOW.has(i) || FINISHED.has(i) ? NOW - ((i * 9773) % 900000) : null,
      finished: FINISHED.has(i),
      tags,
      language: 'en',
    }))
  : Array.from({ length: 3000 }, (_, i) => {
  const reading = i % 37 === 0
  const done = i % 53 === 0
  return {
    id: i + 1,
    title: `${WORDS[(i * 7) % WORDS.length]} of the ${WORDS[(i * 3) % WORDS.length].toLowerCase()} ${i + 1}`,
    authors: [AUTHORS[i % AUTHORS.length]],
    series: i % 11 === 0 ? `Saga ${WORDS[i % WORDS.length]}` : null,
    series_index: i % 11 === 0 ? (i % 5) + 1 : null,
    format: FORMATS[i % FORMATS.length],
    has_cover: false,
    cover_key: null,
    progress: done ? 1 : reading ? ((i * 13) % 90) / 100 + 0.05 : null,
    favorite: i % 29 === 0,
    added_at: NOW - i * 3600,
    read_at: reading || done ? NOW - ((i * 977) % 100000) : null,
    finished: done,
    tags: [SUBJECTS[i % SUBJECTS.length], ...(i % 4 === 0 ? [SUBJECTS[(i + 1) % SUBJECTS.length]] : [])],
    language: LANGUAGES[i % LANGUAGES.length],
  }
})
// `?more` adds books in the less common formats.
if (typeof location !== 'undefined' && new URLSearchParams(location.search).has('more'))
  for (const format of ['fb2', 'docx', 'djvu'] as Format[])
    rows.push({ ...rows[1], id: rows.length + 1, title: `Sample in ${format.toUpperCase()}`, format, progress: null, read_at: null, finished: false })

// `?audio` adds an audiobook, the newest of the library.
if (typeof location !== 'undefined' && new URLSearchParams(location.search).has('audio'))
  rows.push({
    ...rows[0],
    id: rows.length + 1,
    title: SHOWCASE ? 'Frankenstein' : 'Tales by Ear',
    authors: [SHOWCASE ? 'Mary Shelley' : 'Ana Paz'],
    series: null,
    series_index: null,
    format: 'audio',
    progress: null,
    favorite: false,
    added_at: NOW + 60,
    read_at: null,
    finished: false,
    tags: ['Classics', 'Horror'],
  })

// `?manga` adds three volumes of a manga nobody has filled in.
if (typeof location !== 'undefined' && new URLSearchParams(location.search).has('manga'))
  for (const n of [1, 2, 3])
    rows.push({
      ...rows[0],
      id: rows.length + 1,
      title: `Blame! Master Edition Tomo ${n}`,
      authors: [],
      series: 'Blame! Master Edition',
      series_index: n,
      format: 'cbr',
      progress: null,
      favorite: false,
      read_at: null,
      finished: false,
      tags: [],
    })
// `?volumes` adds series of two volumes: books in EPUB and PDF, and a manhwa in PDF.
if (typeof location !== 'undefined' && new URLSearchParams(location.search).has('volumes'))
  for (const [name, format, tags] of [['Ink Road', 'epub', []], ['Paper Road', 'pdf', []], ['Tower Road', 'pdf', ['Manhwa']]] as const)
    for (const n of [1, 2])
      rows.push({
        ...rows[0],
        id: rows.length + 1,
        title: `${name} ${n}`,
        authors: ['Volume Writer'],
        series: name,
        series_index: n,
        format,
        progress: null,
        favorite: false,
        read_at: null,
        finished: false,
        tags: [...tags],
      })
// `?misnamed`: the volumes were named from their files, wrongly.
if (typeof location !== 'undefined' && new URLSearchParams(location.search).has('misnamed'))
  for (const row of rows.filter((r) => r.series === 'Blame! Master Edition')) Object.assign(row, { authors: ['Blame Master'], tags: ['Manga'] })

/** Three chapters in two files; the sample sound lasts three seconds. */
function audioBook() {
  if (SHOWCASE) {
    // The chapters of Frankenstein, over silence.
    const names = ['Letters', ...Array.from({ length: 24 }, (_, i) => `Chapter ${i + 1}`)]
    const chapters = names.map((title, file) => ({ title, file, start: 0, seconds: file ? 780 + ((file * 397) % 900) : 1740 }))
    return { files: names.length, chapters, seconds: chapters.reduce((s, c) => s + c.seconds, 0), urls: chapters.map((c) => silence(c.seconds)) }
  }
  const sound = (n: number) => `/dev/fixtures/music.wav?file=${n}`
  return {
    files: 2,
    chapters: [
      { title: 'The Well', file: 0, start: 0, seconds: 1.5 },
      { title: 'The Rope', file: 0, start: 1.5, seconds: 1.5 },
      { title: 'The Bucket', file: 1, start: 0, seconds: 3 },
    ],
    seconds: 6,
    urls: (window as unknown as { __brokenAudio?: boolean }).__brokenAudio ? ['/dev/fixtures/sample.pdf', sound(1)] : [sound(0), sound(1)],
  }
}

function silence(seconds: number): string {
  const size = Math.round(seconds * 3000)
  const header = new DataView(new ArrayBuffer(44))
  const text = (at: number, s: string) => [...s].forEach((c, i) => header.setUint8(at + i, c.charCodeAt(0)))
  text(0, 'RIFF')
  header.setUint32(4, 36 + size, true)
  text(8, 'WAVEfmt ')
  header.setUint32(16, 16, true)
  header.setUint16(20, 1, true)
  header.setUint16(22, 1, true)
  // 3000 samples a second (the least Chromium plays), of one byte.
  header.setUint32(24, 3000, true)
  header.setUint32(28, 3000, true)
  header.setUint16(32, 1, true)
  header.setUint16(34, 8, true)
  text(36, 'data')
  header.setUint32(40, size, true)
  return URL.createObjectURL(new Blob([header, new Uint8Array(size).fill(128)], { type: 'audio/wav' }))
}

const shelves: Shelf[] = [{ id: 1, name: 'To read', book_count: 0 }]

/** Format of a mock book, so the harness can serve the right sample file. */
export const formatOf = (id: number): Format | undefined => rows[id - 1]?.format
const shelfBooks = new Map<number, Set<number>>([[1, new Set()]])

const cmp = (a: string | number | null, b: string | number | null) =>
  a === b ? 0 : a === null ? 1 : b === null ? -1 : a < b ? -1 : 1

function query(q: BookQuery) {
  let list = rows.slice()
  const rare = (window as unknown as { __rareTitle?: string }).__rareTitle
  if (rare) list[0] = { ...list[0], title: rare }
  const text = q.text?.trim().toLowerCase()
  if (text) list = list.filter((r) => `${r.title} ${r.authors.join(' ')} ${r.series ?? ''}`.toLowerCase().includes(text))
  if (q.author_id) list = list.filter((r) => AUTHORS.indexOf(r.authors[0]) + 1 === q.author_id)
  if (q.series) list = list.filter((r) => r.series?.toLowerCase() === q.series!.toLowerCase())
  if (q.format) list = list.filter((r) => r.format === q.format)
  if (q.media) list = list.filter((r) => (r.format === 'audio') === (q.media === 'audiobooks'))
  if (q.tag) list = list.filter((r) => r.tags.some((t) => t.toLowerCase() === q.tag!.toLowerCase()))
  if (q.language) list = list.filter((r) => r.language === q.language!.toLowerCase())
  if (q.shelf_id) list = list.filter((r) => shelfBooks.get(q.shelf_id!)?.has(r.id))
  if (q.favorites_only) list = list.filter((r) => r.favorite)
  if (q.reading_only) list = list.filter((r) => r.read_at !== null && !r.finished)
  if (q.finished_only) list = list.filter((r) => r.finished)
  const by: Record<string, (a: Row, b: Row) => number> = {
    title: (a, b) => cmp(a.title.toLowerCase(), b.title.toLowerCase()),
    author: (a, b) => cmp(a.authors[0], b.authors[0]) || cmp(a.title, b.title),
    series: (a, b) => cmp(a.series, b.series) || cmp(a.series_index, b.series_index) || cmp(a.title, b.title),
    added_desc: (a, b) => b.added_at - a.added_at || b.id - a.id,
    recently_read: (a, b) => cmp(a.read_at === null ? 1 : 0, b.read_at === null ? 1 : 0) || (b.read_at ?? 0) - (a.read_at ?? 0),
    relevance: (a, b) => cmp(a.title, b.title),
  }
  list.sort(by[q.sort ?? 'title'])
  const items = list
    .slice(q.offset, q.offset + q.limit)
    .map(({ added_at: _a, read_at: _r, finished: _f, tags: _t, language: _l, ...s }) => s)
  return { items, total: list.length, offset: q.offset }
}

function book(id: number): Book {
  const r = rows[id - 1]
  if (!r) throw { code: 'not_found', message: `not found: book ${id}` }
  const edited = editedMetadata.get(id)
  const chosenCover = chosenCovers.get(id) ?? null
  const b = mockBook(r, id)
  if (SHOWCASE) {
    // Plain, believable details for screenshots.
    b.metadata = {
      ...b.metadata,
      publisher: null,
      published: YEARS[r.title] ? String(YEARS[r.title]) : null,
      description: ABOUT[r.title] ?? null,
      subtitle: null,
      contributors: [],
      identifiers: [],
      rights: null,
      modified: null,
    }
  }
  return edited || chosenCover
    ? { ...b, metadata: edited ?? b.metadata, cover_key: chosenCover ?? b.cover_key, has_cover: b.has_cover || !!chosenCover }
    : b
}

function mockBook(r: Row, id: number): Book {
  return {
    id: r.id,
    path: `/books/${r.authors[0]}/${r.title}.${r.format}`,
    format: r.format,
    size: 1_234_567,
    fingerprint: `fp${id}`,
    metadata: {
      title: r.title,
      authors: r.authors,
      series: r.series,
      series_index: r.series_index,
      publisher: 'Mock Press',
      language: r.language,
      isbn: null,
      published: r.tags.length ? '2019-04-12' : null,
      description: r.tags.length ? 'A mock book used to test the interface.' : null,
      tags: r.tags,
      page_count: null,
      subtitle: id % 2 ? 'A Novel' : null,
      contributors: [{ name: 'Tess Translator', role: 'trl' }],
      identifiers: [
        { scheme: 'isbn', value: '978-84-01-35230-9' },
        { scheme: 'uuid', value: '7c9e6679-7425-40de-944b-e07fc1f90ae7' },
      ],
      rights: 'All rights reserved',
      source: null,
      modified: '2020-01-15T10:00:00Z',
      format_version: r.format === 'audio' ? 'MP3' : 'EPUB 3.0',
    },
    has_cover: false,
    cover_key: null,
    added_at: r.added_at,
    updated_at: r.added_at,
    missing: false,
    favorite: r.favorite,
    rating: null,
    progress: r.progress === null ? null : { locator: '', percent: r.progress, updated_at: r.read_at ?? NOW, finished: r.finished },
  }
}

const annotations: Annotation[] = []
let nextAnnotation = 1
let clock = NOW

let dictionaries: { id: string; name: string; word_count: number; about: string | null }[] = SHOWCASE
  ? [{ id: 'wiktionary-en-en-20261207/en-en.ifo', name: 'Wiktionary English-English', word_count: 812474, about: null }]
  : [
  { id: 'en/test.ifo', name: 'Test English Dictionary', word_count: 2, about: 'Made by <b>Someone</b>.<br>Licence: CC BY-SA' },
  { id: 'freedict-cat-spa-2025.11.23.stardict/cat-spa.ifo', name: 'Català-español', word_count: 27177, about: null },
]
let onlineDictionaries = false
const DICTIONARY_OFFERS = (
  [
    ['eng-spa', 68800, 3163560, '2026.12.07', 'CC BY-SA'],
    ['fra-spa', 55747, 1760752, '2026.12.07', 'CC BY-SA'],
    ['cat-spa', 27585, 904752, '2026.12.07', 'CC BY-SA'],
    ['spa-eng', 4502, 94784, '0.3.1', 'GNU GPL'],
    ['deu-eng', 517534, 36436044, '1.9-fd1', 'GNU GPL'],
    ['fra-eng', 8505, 130000, '0.4.1', 'GNU GPL'],
    ['jpn-eng', 173747, 6113204, '0.1', 'CC BY-SA'],
  ] as const
)
  .map(([id, words, size, edition, licence]) => ({ id: id as string, source: 'FreeDict', folder: `freedict-${id}-`, name: null as string | null, from: id.slice(0, 3), to: id.slice(4), words: words as number, size: size as number, edition: edition as string, licence: licence as string }))
  .concat(
    (
      [
        ['es', 'es', 'Español', 124929, 23178063],
        ['en', 'en', 'English', 812474, 140965521],
        ['fr', 'es', 'Francés', 9077, 889381],
        ['la', 'en', 'Latin', 53000, 9100000],
        ['roa-opt', 'en', 'Old Galician-Portuguese', 5000, 299000],
        ['en', 'simple', 'English', 30228, 4169785],
      ] as const
    ).map(([from, to, name, words, size]) => ({ id: `wiktionary-${from}-${to}`, source: 'Wiktionary', folder: `wiktionary-${from}-${to}-`, name, from, to, words, size, edition: '20261207', licence: 'CC BY-SA' })),
  )
const DEFINITIONS: Record<string, string> = {
  logbook:
    '<div>/<font color="gray">x</font>/<br><div>noun</div></div>A book of records.<div>diario</div><ol><li>First sense.<ol><li><div>bitácora</div></li></ol></li><li><div>registro</div></li></ol>',
  keeper: 'A person who looks after something, such as a lighthouse.',
}

let readerSettings: unknown = null
// ?updated: Biblion was just updated from 0.3.2, so it says what is new.
let uiSettings: unknown = new URLSearchParams(location.search).has('updated') ? { seenVersion: '0.3.2' } : null
let ambienceSettings: unknown = null
let watchFolders = true
let onlineMetadata = false
let onlineAuthors = new URLSearchParams(location.search).has('authors')
const notThis = new Set<string>()
let onlineComics = false
let freeSources: string[] = []
const freeOwned = new Map<string, number>()
function freeBooks(source: string, text: string, page: number) {
  const all = Array.from({ length: 30 }, (_, i) => ({
    id: String(100 + i),
    title: ['Frankenstein', 'Dracula', 'Emma', 'Middlemarch', 'Marianela', 'Trafalgar'][i % 6] + (i < 6 ? '' : `, part ${Math.floor(i / 6) + 1}`),
    authors: [['Mary Shelley', 'Bram Stoker', 'Jane Austen', 'George Eliot', 'Benito Pérez Galdós', 'Benito Pérez Galdós'][i % 6]],
    language: i % 6 > 3 ? 'es' : 'en',
    duration: source === 'librivox' ? 3600 * (i + 2) : null,
  })).filter((b) => `${b.title} ${b.authors[0]}`.toLowerCase().includes(text.toLowerCase()))
  return { items: all.slice(page * 25, page * 25 + 25), more: all.length > (page + 1) * 25 }
}
const editedMetadata = new Map<number, Metadata>()
const chosenCovers = new Map<number, string>()

// Online sources, made up: "zzz" finds nothing, "offline" fails like a lost
// connection, and "manga" makes Open Library fail while AniList answers.
function showcaseSearch(title: string): SourceResults[] {
  const words = title.toLowerCase().split(/\s+/).filter(Boolean)
  const hit = CLASSICS.filter(([t]) => words.some((w) => t.toLowerCase().includes(w)))
  const authors = new Set(hit.map((c) => c[1]))
  const related = CLASSICS.filter((c) => authors.has(c[1]) && !hit.includes(c))
  const candidates: MdCandidate[] = [...hit, ...related].slice(0, 6).map(([t, a, series, , tags], i) => ({
    source: 'openlibrary', key: `/works/OL${900 + i}W`, kind: null, title: t, subtitle: null, alt_titles: [], authors: [a],
    year: YEARS[t] ?? null, publishers: [], isbn: null, cover: `ol:${700 + i}`, languages: ['en'], pages: 300 + i * 41,
    editions: [263, 118, 96, 54, 41, 30][i] ?? 12, volumes: null, subjects: [...tags, ...(series ? [series] : [])], description: null, url: null,
  }))
  return [
    { source: 'openlibrary', label: 'Open Library', candidates, error: null },
    { source: 'anilist', label: 'AniList', candidates: [], error: null },
  ]
}

function mdSearch(title: string, author: string): SourceResults[] {
  if (SHOWCASE) return showcaseSearch(title)
  if (/offline/i.test(title)) throw { code: 'offline', message: 'Could not reach Open Library: no connection' }
  if (/zzz/i.test(title)) return [
    { source: 'openlibrary', label: 'Open Library', candidates: [], error: null },
    { source: 'anilist', label: 'AniList', candidates: [], error: null },
  ]
  // As the real ones: no source knows volumes, and AniList no editions.
  if (/tomo \d/i.test(title)) return mdSearch('zzz', author)
  if (/edition$/i.test(title)) return [mdSearch('Blame', author)[0], mdSearch('zzz', author)[1]]
  const base = title.trim() || 'Untitled'
  const blank = { subtitle: null, alt_titles: [], publishers: ['Mock Press'], isbn: null, languages: ['en'], pages: null, editions: 0, volumes: null, description: null, url: null, kind: null }
  const books: MdCandidate[] = [0, 1, 2, 3, 4].map((i) => ({
    ...blank,
    source: 'openlibrary',
    key: `/works/OL${100 + i}W`,
    title: i === 0 ? base : `${base} ${['(Illustrated)', 'Collected', 'Annotated', 'Revisited'][i - 1]}`,
    subtitle: i === 0 ? 'There and Back Again' : null,
    authors: [author.trim() || 'Anne Author'],
    year: 1937 + i * 11,
    cover: i === 3 ? null : `ol:${9000 + i}`,
    pages: 300 + i,
    editions: i === 0 ? 482 : 3,
    subjects: ['Dragons', 'Adventure', 'Maps'],
  }))
  const comics: MdCandidate[] = [
    { ...blank, source: 'anilist', key: '105398', kind: 'Manhwa', title: `${base} Saga`, alt_titles: ['Na Honjaman'], authors: ['Chugong'], year: 2018, cover: 'https://s4.anilist.co/file/anilistcdn/a.jpg', volumes: 14, subjects: ['Action', 'Fantasy'], description: 'Hunters fight monsters in dungeons.', url: 'https://anilist.co/manga/105398' },
    { ...blank, source: 'anilist', key: '2', kind: 'Light novel', title: `Another ${base}`, authors: ['Someone Else'], year: 2015, cover: null, subjects: ['Romance'] },
  ]
  return [
    /manga/i.test(title)
      ? { source: 'openlibrary', label: 'Open Library', candidates: [], error: 'Could not reach Open Library: timed out' }
      : { source: 'openlibrary', label: 'Open Library', candidates: books, error: null },
    { source: 'anilist', label: 'AniList', candidates: comics, error: null },
  ]
}

/** A series from the comics database, and one of its issues. */
function gcdSearch(title: string): SourceResults {
  const series = (key: string, title: string, issues: number): MdCandidate => ({
    source: 'gcd', key, kind: 'Comic', title, subtitle: null, alt_titles: [], authors: [], year: 2012, publishers: ['Avatar Press'], isbn: null,
    cover: null, languages: ['en'], pages: null, editions: 0, volumes: null, issues, subjects: [], description: null, url: `https://www.comics.org/series/${key}/`,
  })
  return { source: 'gcd', label: 'Grand Comics Database', candidates: /zzz/i.test(title) ? [] : [series('64241', `${title} Comics`, 100)], error: null }
}

function gcdIssue(number: string | null): MdDetails {
  if (number === '3' && !new URLSearchParams(location.search).has('gap')) throw { code: 'online_error', message: 'Grand Comics Database answers only 30 searches an hour. Try again later.' }
  // As for many real issues, nobody wrote down who made the second.
  if (number === '2' && new URLSearchParams(location.search).has('gap')) return { description: null, subjects: ['Horror-suspense'], subtitle: null, authors: [], published: '2015-02' }
  return { description: null, subjects: ['Horror-suspense'], subtitle: `Story ${number}`, authors: [new URLSearchParams(location.search).has('gap') ? 'Matt Kindt' : `Writer ${number}`, 'Rafa Lopez'], published: `2015-0${number}` }
}

/** A small coloured JPEG standing in for a downloaded cover. */
async function mockCover(id: number): Promise<ArrayBuffer> {
  const canvas = new OffscreenCanvas(180, 270)
  const g = canvas.getContext('2d')!
  const grad = g.createLinearGradient(0, 0, 180, 270)
  grad.addColorStop(0, `hsl(${(id * 47) % 360} 55% 45%)`)
  grad.addColorStop(1, `hsl(${(id * 47 + 60) % 360} 60% 22%)`)
  g.fillStyle = grad
  g.fillRect(0, 0, 180, 270)
  if (!SHOWCASE) {
    g.fillStyle = 'rgb(255 255 255 / 0.85)'
    g.font = 'bold 22px serif'
    g.fillText(`Cover ${id}`, 24, 140)
  }
  return (await canvas.convertToBlob({ type: 'image/jpeg' })).arrayBuffer()
}
let autoBackup = true
let musicFolder: string | null = null

const sounds = (head: number[], n: number, f: (i: number) => number) => {
  const out = new ArrayBuffer(12 + n * 2)
  new Uint32Array(out, 0, 3).set(head)
  const samples = new Int16Array(out, 12)
  for (let i = 0; i < n; i++) samples[i] = f(i) * 32000
  return out
}
/** Songs of twenty seconds: one tone each. */
function pieceMock(track: number, from: number, seconds: number) {
  const [rate, lasts] = [8000, 20]
  const n = Math.max(0, Math.min(seconds, lasts - from)) * rate
  return sounds([rate, lasts * 1000, Number(from + seconds >= lasts)], n * 2, (i) => 0.2 * Math.sin(((i >> 1) / rate) * (220 + track * 40) * 2 * Math.PI))
}
/** Plucked tones instead of the recordings, or the recordings if they are there. */
async function instrumentMock(name: string) {
  const { INSTRUMENTS } = await import('../src/lib/ambience/band')
  const { notes, slot } = INSTRUMENTS[name as keyof typeof INSTRUMENTS]
  const rate = 8000
  return sounds([rate, 1, 0], notes.length * slot * rate, (i) => {
    const t = (i % (slot * rate)) / rate
    return 0.6 * Math.exp(-t * 1.5) * Math.sin(t * 440 * 2 ** ((notes[Math.floor(i / (slot * rate))] - 69) / 12) * 2 * Math.PI)
  })
}
let audioRoots: string[] = []
let mangaOn = false
let bookRoots = ['/books']
// Chosen already, unless the page asks for a first start (?firstrun).
let biblionFolder: string | null =
  typeof location !== 'undefined' && new URLSearchParams(location.search).has('firstrun') ? (sessionStorage.getItem('biblion-folder') ?? null) : '/home/ana/Biblion'
const mangaSaved = new Set<string>()
// The manga engine's world: a list once added, a few extensions, and what
// their sources find. Nothing is offered before a list is added.
let mangaLists: { name: string; indexUrl: string }[] = []
const mangaExtensions = [
  ['Inkwell Comics', 'en', false],
  ['Tinta Manga', 'es', false],
  ['Hojas de Papel', 'es', false],
  ['Panel House', 'all', false],
  ['Night Pages', 'en', true],
  ['Ronin Scans', 'en', false],
].map(([name, lang, isNsfw], i) => ({
  pkgName: `ext.${i}`,
  name: name as string,
  lang: lang as string,
  isNsfw: isNsfw as boolean,
  isInstalled: false,
  hasUpdate: false,
  iconUrl: `/api/v1/extension/icon/ext.${i}`,
  versionName: '1.4.2',
}))
function mangaSources() {
  return mangaExtensions
    .filter((e) => e.isInstalled)
    .map((e, i) => ({ id: String(9000 + Number(e.pkgName.slice(4))), name: e.name, lang: e.lang, displayName: `${e.name} (${e.lang})`, iconUrl: e.iconUrl, isNsfw: e.isNsfw, supportsLatest: true, i }))
}
async function mangaQuery(query: string, v: Record<string, unknown>) {
  if (!mangaOn) throw { code: 'disabled', message: 'Manga is turned off in Settings' }
  if (!engine.installed) throw { code: 'engine', message: 'The manga engine is not downloaded yet' }
  engine.run = 'running'
  await new Promise((r) => setTimeout(r, 120))
  const offered = () => (mangaLists.length ? mangaExtensions : [])
  if (query.includes('fetchExtensions')) return { fetchExtensions: { extensions: offered(), extensionStores: mangaLists } }
  if (query.includes('addExtensionStore')) {
    const u = String(v.u)
    if (!/^https?:\/\/.+\.json$/.test(u)) throw { code: 'engine', message: 'Provided store url is not valid' }
    mangaLists = mangaLists.filter((l) => l.indexUrl !== u).concat({ name: 'Community list', indexUrl: u })
    return { addExtensionStore: { extensionStore: mangaLists.at(-1) } }
  }
  if (query.includes('removeExtensionStore')) {
    mangaLists = mangaLists.filter((l) => l.indexUrl !== v.u)
    return { removeExtensionStore: { clientMutationId: null } }
  }
  if (query.includes('updateExtension')) {
    const e = mangaExtensions.find((x) => x.pkgName === v.id)!
    await new Promise((r) => setTimeout(r, 300))
    e.isInstalled = !query.includes('uninstall')
    return { updateExtension: { extension: { ...e } } }
  }
  if (query.includes('fetchManga(')) {
    const id = Number(v.id)
    return { fetchManga: { manga: { id, title: 'The Quiet Tide', thumbnailUrl: `/api/v1/manga/${id}/thumbnail`, author: 'Aki Moro', artist: 'Ren Sato', description: 'A lighthouse keeper finds a girl washed ashore who remembers nothing but the songs of the sea.', genre: ['Drama', 'Fantasy', 'Slice of life'], status: 'ONGOING', source: { displayName: 'Inkwell Comics (EN)' } } } }
  }
  if (query.includes('fetchChapters')) {
    const base = Number(v.id) * 100
    return { fetchChapters: { chapters: Array.from({ length: 12 }, (_, i) => ({ id: base + i + 1, name: `Chapter ${12 - i}`, chapterNumber: 12 - i, scanlator: 'Tide Team', uploadDate: String(Date.UTC(2026, 0, 1 + i * 7)) })) } }
  }
  if (query.includes('source(id')) {
    return {
      source: {
        filters: [
          { __typename: 'SelectFilter', name: 'Type', values: ['All', 'Manga', 'Manhwa', 'Webtoon'], selectDefault: 0 },
          { __typename: 'SortFilter', name: 'Order', values: ['Popular', 'Latest', 'Title'], sortDefault: { index: 0, ascending: false } },
          { __typename: 'CheckBoxFilter', name: 'Completed only', checkDefault: false },
          { __typename: 'GroupFilter', name: 'Genres', filters: ['Action', 'Comedy', 'Drama', 'Fantasy', 'Romance'].map((name) => ({ __typename: 'TriStateFilter', name, triDefault: 'IGNORE' })) },
        ],
      },
    }
  }
  if (query.includes('sources')) return { sources: { nodes: mangaSources() } }
  if (query.includes('fetchSourceManga')) {
    const source = mangaSources().find((s) => s.id === v.s)!
    const words = String(v.q ?? '').toLowerCase()
    const titles = ['Moonlit Blade', 'The Quiet Tide', 'Paper Lanterns', 'Iron Garden', 'Starfall Academy', 'A Thousand Cranes', 'Ember Road', 'Glass Fox']
    ;(window as unknown as { __mangaFilters?: unknown }).__mangaFilters = v.f
    const page = Number(v.p ?? 1)
    const mangas = titles
      .map((t) => (page > 1 ? `${t} ${page}` : t))
      .filter((t) => !words || t.toLowerCase().includes(words))
      .filter((_, i) => !(v.f as { position: number }[] | null)?.length || i % 2 === 0)
      .map((title, i) => ({ id: Number(source.id) * 1000 + page * 10 + i, title: `${title}`, thumbnailUrl: `/api/v1/manga/${Number(source.id) * 10 + i}/thumbnail`, author: i % 3 ? 'Aki Moro' : null }))
    return { fetchSourceManga: { mangas, hasNextPage: page < 3 } }
  }
  throw { code: 'engine', message: `mock: no answer for ${query.slice(0, 40)}` }
}
const engine = { offered: true, installed: false, version: 'v2.4.2373', size: 244_709_463, run: 'stopped', error: null as string | null }

// Chosen already, unless the page asks to start without (?nofolders).
const downloadFolders: Record<string, string> =
  typeof location !== 'undefined' && new URLSearchParams(location.search).has('nofolders')
    ? {}
    : { gutenberg: '/books/Project Gutenberg', librivox: '/audio/LibriVox', catalog: '/books/Catalogs' }
const folderInfo = () =>
  (['gutenberg', 'librivox', 'catalog', 'manga'] as const).map((service) => ({
    service,
    folder: downloadFolders[service] ?? null,
    available: true,
    suggested: { gutenberg: '/books/Project Gutenberg', librivox: '/home/ana/Biblion/LibriVox', catalog: '/books/Catalogs', manga: '/books/Manga' }[service],
  }))
const MOCK_TRACKS = ['Morning light', 'Slow river', 'Reading by the window', 'Night garden'].map((title, index) => ({
  index,
  url: `/dev/fixtures/music.wav?track=${index}`,
  title,
  folder: index < 2 ? 'Calm piano' : '',
}))
let restoredBackup: { path: string; settings: boolean } | null = null
const savedFiles: { path: string; contents: string }[] = []
;(window as unknown as { __saved: typeof savedFiles }).__saved = savedFiles

// Reading log: what the readers send, on top of a made-up history so the
// statistics screen has something to show.
const readingLog = new Map<string, { book: number; day: string; seconds: number; pages: number }>()
{
  const dayOf = (t: number) => {
    const d = new Date(t)
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
  }
  for (let i = 1; i < 240; i++) {
    if ((i * 7) % 10 < 4) continue // some days without reading
    const book = 1 + ((i * 37) % Math.min(120, rows.length))
    const day = dayOf(Date.now() - i * 86_400_000)
    readingLog.set(`${book}|${day}`, { book, day, seconds: 300 + ((i * 1013) % 4200), pages: 4 + ((i * 13) % 40) })
  }
}

function readingStats(from: string, to: string, finishedFrom: number, finishedTo: number) {
  const entries = [...readingLog.values()].filter((e) => e.day >= from && e.day <= to)
  const days = new Map<string, { day: string; seconds: number; pages: number }>()
  const books = new Map<number, number>()
  const authors = new Map<string, number>()
  for (const e of entries) {
    const d = days.get(e.day) ?? { day: e.day, seconds: 0, pages: 0 }
    d.seconds += e.seconds
    d.pages += e.pages
    days.set(e.day, d)
    books.set(e.book, (books.get(e.book) ?? 0) + e.seconds)
    const a = rows[e.book - 1].authors[0]
    authors.set(a, (authors.get(a) ?? 0) + e.seconds)
  }
  const top = <K>(m: Map<K, number>) => [...m].sort((a, b) => b[1] - a[1]).slice(0, 8)
  const finished = rows
    .filter((r) => r.finished)
    .map((r, i) => ({ book: r as BookSummary, finished_at: Math.floor(Date.now() / 1000) - i * 9 * 86_400 }))
    .filter((f) => f.finished_at >= finishedFrom && f.finished_at < finishedTo)
  return {
    days: [...days.values()].sort((a, b) => (a.day < b.day ? -1 : 1)),
    finished,
    top_books: top(books).map(([id, seconds]) => ({ book: rows[id - 1] as BookSummary, seconds })),
    top_authors: top(authors).map(([name, seconds]) => ({ name, seconds })),
    books_read: books.size,
  }
}

// Library health: a few duplicate groups, unreadable and missing books.
const forgotten = new Set<number>()
const unreadable = new Map<number, string>(
  Array.from({ length: 30 }, (_, i) => [100 + i, i % 3 ? 'corrupt or invalid file (zip): invalid Zip archive: Could not find EOCD' : 'corrupt or invalid file (epub): corrupt deflate stream']),
)
const missingIds = new Set([200, 201, 202, 203, 204])
const IDENTICAL = [[1, 2], [3, 4, 5]]
const SAME_BOOK = [[10, 11]]

function healthBook(id: number): HealthBook {
  const r = rows[id - 1]
  return {
    id,
    title: r.title,
    authors: r.authors,
    format: r.format,
    cover_key: null,
    path: `/books/${r.authors[0]}/${id % 2 ? 'copies/' : ''}${r.title}.${r.format}`,
    size: 400_000 + ((id * 7919) % 900_000),
    added_at: r.added_at,
    progress: r.progress,
    annotations: id % 4,
    favorite: r.favorite,
    error: unreadable.get(id) ?? null,
    missing: missingIds.has(id),
  }
}

function duplicateGroups(kind: DuplicateKind): DuplicateGroup[] {
  return (kind === 'identical' ? IDENTICAL : SAME_BOOK)
    .map((ids) => ids.filter((id) => !forgotten.has(id)).map(healthBook))
    .filter((books) => books.length > 1)
    .map((books) => {
      if (kind === 'identical') books.forEach((b) => (b.size = books[0].size))
      const total = books.reduce((n, b) => n + b.size, 0)
      return { kind, books, wasted: total - Math.max(...books.map((b) => b.size)) }
    })
}

function forget(ids: number[]) {
  for (const id of ids) {
    forgotten.add(id)
    unreadable.delete(id)
    missingIds.delete(id)
  }
}
declare global {
  interface Window {
    __calls: { cmd: string; args: Record<string, unknown> }[]
    __nextPath?: string
    __update?: string
    __unplugged?: boolean
    __offline?: boolean
  }
}
window.__calls = []

// Voices: `?voices` has them downloaded already.
const VOICE_PACKS: Record<string, number> = { 'supertonic-3': 145_310_775, kokoro: 104_727_982, 'pocket-es': 387_154_789, 'pocket-en': 387_153_249, 'pocket-de': 387_153_728, 'pocket-it': 387_153_972, 'pocket-pt': 387_154_895 }
const voicePacks = new Set<string>((typeof location !== 'undefined' && new URLSearchParams(location.search).get('voices')?.split(',').map((v) => v || 'supertonic-3')) || [])
// `?update=0.3.1`: looking at start is on, and that version is out.
const UPDATE = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('update') : null
let checkUpdates = UPDATE !== null
let onlineVoices = false

// OPDS catalogs: one imitation server, with shelves, books and a search.
let onlineCatalogs = false
let catalogList: { id: string; name: string; url: string; user: string | null; password?: string | null }[] = []
const CAT = 'https://books.example/opds'
const catBook = (n: number, title: string, author: string, formats: string[]) => ({
  title,
  authors: [author],
  summary: `A book of the imitation catalog, number ${n}.`,
  language: 'en',
  published: `19${10 + n}`,
  link: null,
  cover: `${CAT}/cover/${n}`,
  files: formats.map((format) => ({ url: `${CAT}/get/${n}.${format}`, format, size: 200_000 * n })),
  others: 0,
})
function catalogFeed(url: string) {
  const search = `${CAT}/search?q={searchTerms}`
  if (url.startsWith(`${CAT}/search`)) {
    const q = decodeURIComponent(url.split('q=')[1] ?? '').toLowerCase()
    const all = [catBook(1, 'The Lighthouse', 'Mara Quill', ['epub', 'pdf']), catBook(2, 'Salt Roads', 'Ivo Brenn', ['epub'])]
    return { url, title: `Search: ${q}`, entries: all.filter((b) => b.title.toLowerCase().includes(q)), next: null, search }
  }
  if (url === `${CAT}/new`) {
    return {
      url,
      title: 'Recently added',
      entries: [catBook(1, 'The Lighthouse', 'Mara Quill', ['epub', 'pdf']), catBook(2, 'Salt Roads', 'Ivo Brenn', ['epub']), catBook(3, 'Paper Moons', 'Ana Ruiz', ['cbz'])],
      next: null,
      search,
    }
  }
  const shelf = (title: string, link: string) => ({ title, authors: [], summary: null, language: null, published: null, link, cover: null, files: [], others: 0 })
  return { url: CAT, title: 'Home library', entries: [shelf('Recently added', `${CAT}/new`), shelf('Authors', `${CAT}/authors`)], next: null, search }
}
const voiceStatus = () => Object.entries(VOICE_PACKS).map(([id, size]) => ({ id, size, installed: voicePacks.has(id), done: voicePacks.has(id) ? size : 0 }))
// The list of downloads: one step every 150 ms, one at a time. The network
// is "cut" while `window.__offline` is true.
let downloadList: DownloadItem[] = []
let showDownloads: (l: DownloadItem[]) => void = () => {}
const tellDownloads = () => showDownloads(structuredClone(downloadList))
const findDownload = (a: Record<string, unknown>) => downloadList.find((d) => d.kind === a.kind && d.id === a.id)
setInterval(() => {
  const d = downloadList.find((x) => x.state === 'running') ?? downloadList.find((x) => x.state === 'queued' || (x.state === 'waiting' && !window.__offline))
  if (!d) return
  d.state = window.__offline ? 'waiting' : 'running'
  d.error = window.__offline ? 'Could not reach LibriVox: timeout' : null
  if (!window.__offline) d.done = Math.min(d.total, d.done + d.total / 6)
  if (d.done >= d.total) finishDownload(d)
  tellDownloads()
}, 150)
function finishDownload(d: DownloadItem) {
  d.state = 'done'
  if (d.kind === 'voice') voicePacks.add(d.id)
  else if (d.kind === 'suwayomi') engine.installed = true
  else if (d.kind === 'manga') {
    mangaSaved.add(d.id)
    d.book = 1
  }
  else if (d.kind === 'dictionary') {
    const offer = DICTIONARY_OFFERS.find((o) => o.id === d.id)!
    dictionaries = dictionaries
      .filter((x) => !x.id.startsWith(offer.folder))
      .concat({ id: `${offer.folder}${offer.edition}/${offer.id}.ifo`, name: `${offer.source} ${offer.id}`, word_count: offer.words, about: null })
  } else freeOwned.set(d.kind + d.id, (d.book = rows[0].id))
}

/** A soft tone, short enough for the tests: 12 ms for each letter. */
async function sayMock(pack: string, say: { text: string; voice: string }) {
  const rate = pack === 'supertonic-3' ? 44_100 : 24_000
  await new Promise((r) => setTimeout(r, 30))
  const sound = new Int16Array(Math.round(say.text.length * 0.012 * rate))
  for (let i = 0; i < sound.length; i++) sound[i] = Math.sin((i / rate) * (330 - say.voice.charCodeAt(0)) * 2 * Math.PI) * 3000
  return sound.buffer
}

let embedStop = false
async function embedDetails(ids: number[], replace: boolean, progress: { onmessage: (n: number) => void }) {
  embedStop = false
  const report = { written: 0, copied: 0, converted: 0, failed: [] as [string, string][], cancelled: false }
  for (const [i, id] of ids.entries()) {
    progress.onmessage(i)
    await new Promise((r) => setTimeout(r, 120))
    if (embedStop) return { ...report, cancelled: true }
    if (rows[id - 1].format === 'cbr' && replace) {
      rows[id - 1].format = 'cbz'
      report.converted++
    } else if (rows[id - 1].format === 'cbr') report.copied++
    else report.written++
  }
  return report
}

export function handle(cmd: string, args: Record<string, unknown>): unknown {
  window.__calls.push({ cmd, args })
  const count = (f: (r: Row) => boolean) => rows.filter(f).length
  switch (cmd) {
    case 'get_roots':
      return bookRoots
    case 'add_root':
      if (!bookRoots.includes(args.path as string)) bookRoots = [...bookRoots, args.path as string]
      return bookRoots
    case 'remove_root':
      bookRoots = bookRoots.filter((r) => r !== args.path)
      return bookRoots
    case 'get_online_manga':
      return mangaOn
    case 'set_online_manga':
      mangaOn = args.on as boolean
      if (!mangaOn) engine.run = 'stopped'
      return null
    case 'manga_engine':
      return { ...engine }
    case 'start_manga_engine':
      engine.run = 'starting'
      return new Promise((r) => setTimeout(() => r({ ...engine, run: (engine.run = 'running') }), 300))
    case 'stop_manga_engine':
      engine.run = 'stopped'
      return { ...engine }
    case 'remove_manga_engine':
      Object.assign(engine, { installed: false, run: 'stopped' })
      return { ...engine }
    case 'manga_query':
      return mangaQuery(args.query as string, (args.variables ?? {}) as Record<string, unknown>)
    case 'manga_saved':
      return Object.fromEntries((args.ids as string[]).filter((id) => mangaSaved.has(id)).map((id) => [id, 1]))
    case 'manga_image':
      return mockCover(Number(String(args.path).replace(/\D/g, '').slice(-3)) || 5)
    case 'biblion_folder':
      return { folder: biblionFolder, suggested: '/home/ana/Biblion', data: '/home/ana/.local/share/biblion', trouble: null }
    case 'choose_biblion_folder':
      if (!String(args.path).startsWith('/')) throw { code: 'invalid_argument', message: 'Choose a whole folder path' }
      biblionFolder = args.path as string
      sessionStorage.setItem('biblion-folder', biblionFolder)
      // The real app starts again here; the page reloads as it would.
      setTimeout(() => location.reload(), 50)
      return null
    case 'download_folder_plan':
      return args.service === 'manga' ? { count: 3, bytes: 42_000_000 } : { count: 0, bytes: 0 }
    case 'change_download_folder':
      downloadFolders[args.service as string] = args.path as string
      return { moved: args.bring && args.service === 'manga' ? 3 : 0, kept: 0 }
    case 'download_folders':
      return folderInfo()
    case 'set_download_folder':
      downloadFolders[args.service as string] = args.path as string
      if (args.service === 'librivox' && !audioRoots.some((r) => (args.path as string).startsWith(r))) audioRoots = [...audioRoots, args.path as string]
      return folderInfo()
    case 'get_audio_roots':
      return audioRoots
    case 'add_audio_root':
      audioRoots = [...audioRoots, args.path as string]
      return audioRoots
    case 'remove_audio_root':
      audioRoots = audioRoots.filter((r) => r !== args.path)
      return audioRoots
    case 'audio_book':
      return audioBook()
    case 'is_scanning':
      return false
    case 'scan':
      return { found: rows.length, unchanged: rows.length, added: 0, updated: 0, missing: 0, errors: 0, covers: 0, elapsed_ms: 900, error_samples: [] }
    case 'cancel_scan':
      return null
    case 'list_books':
      return query(args.query as BookQuery)
    case 'correct_search': {
      // "abbyss" finds nothing; "rivre" is in a title, "river" in many.
      const text = { abbyss: 'abyss', rivre: 'river' }[(args.text as string).toLowerCase()]
      return text ? { text, total: query({ text, sort: 'title', offset: 0, limit: 1 } as BookQuery).total } : null
    }
    case 'get_book':
      return book(args.id as number)
    case 'stats':
      return {
        books: rows.length,
        missing: 0,
        authors: AUTHORS.length,
        series: new Set(rows.map((r) => r.series).filter(Boolean)).size,
        with_cover: 0,
        total_bytes: rows.length * 1_234_567,
        by_format: (['epub', 'pdf', 'mobi', 'azw3', 'cbz', 'cbr', 'fb2', 'docx', 'djvu', 'audio'] as Format[]).map((f) => [f, count((r) => r.format === f)]),
      }
    case 'list_authors': {
      const items = AUTHORS.map((name, i) => ({ id: i + 1, name, book_count: count((r) => r.authors[0] === name) })).filter((a) =>
        named(a.name, args.prefix as string | null),
      ).sort((a, b) => Number(starts(b.name, args.prefix as string | null)) - Number(starts(a.name, args.prefix as string | null)))
      return { items: items.slice(args.offset as number, (args.offset as number) + (args.limit as number)), total: items.length, offset: args.offset }
    }
    case 'list_series': {
      const names = [...new Set(rows.map((r) => r.series).filter((s): s is string => !!s))].filter((s) => named(s, args.text as string | null)).sort()
      const items = names.map((n) => [n, count((r) => r.series === n)])
      return { items: items.slice(args.offset as number, (args.offset as number) + (args.limit as number)), total: items.length, offset: args.offset }
    }
    case 'set_favorite':
      rows[(args.id as number) - 1].favorite = args.favorite as boolean
      return null
    case 'list_shelves':
      return shelves.map((s) => ({ ...s, book_count: shelfBooks.get(s.id)?.size ?? 0 }))
    case 'create_shelf': {
      const id = shelves.length + 1
      shelves.push({ id, name: args.name as string, book_count: 0 })
      shelfBooks.set(id, new Set())
      return id
    }
    case 'set_in_shelf': {
      const set = shelfBooks.get(args.shelf as number)!
      if (args.member) set.add(args.book as number)
      else set.delete(args.book as number)
      return null
    }
    case 'add_to_shelf': {
      const set = shelfBooks.get(args.shelf as number)!
      const before = set.size
      for (const id of args.books as number[]) set.add(id)
      return set.size - before
    }
    case 'set_favorites':
      for (const id of args.books as number[]) rows[id - 1].favorite = args.favorite as boolean
      return (args.books as number[]).length
    case 'set_finished':
      for (const id of args.books as number[]) rows[id - 1].progress = args.finished ? 1 : null
      return (args.books as number[]).length
    case 'edit_books':
      return (args.ids as number[]).length
    case 'files_plan': {
      const o = args.order as { books: number[]; folder: string | null }
      const steps = o.books.map((id) => {
        const b = book(id)
        return { id, from: b.path, to: `${o.folder ?? '/books'}/${b.metadata.title} - ${b.metadata.authors[0]}.epub` }
      })
      return { steps: steps.slice(0, 200), total: steps.length, bytes: steps.length * 2_000_000, same: 0, missing: 0 }
    }
    case 'files_run':
      return { done: (args.order as { books: number[] }).books.length, failed: [], cancelled: false }
    case 'files_undo':
      return { done: 2, failed: [], cancelled: false }
    case 'files_cancel':
      return null
    case 'remove_from_shelf': {
      const set = shelfBooks.get(args.shelf as number)
      if (!set) throw { code: 'not_found', message: 'not found' }
      let removed = 0
      for (const id of args.books as number[]) removed += set.delete(id) ? 1 : 0
      return removed
    }
    case 'rename_shelf': {
      const s = shelves.find((x) => x.id === args.id)
      if (!s) throw { code: 'not_found', message: 'not found' }
      if (shelves.some((x) => x !== s && x.name.toLowerCase() === (args.name as string).toLowerCase()))
        throw { code: 'already_exists', message: 'A collection with that name already exists' }
      s.name = args.name as string
      return null
    }
    case 'delete_shelf': {
      const i = shelves.findIndex((x) => x.id === args.id)
      if (i < 0) throw { code: 'not_found', message: 'not found' }
      shelves.splice(i, 1)
      shelfBooks.delete(args.id as number)
      return null
    }
    case 'list_tags': {
      const items = SUBJECTS.filter((s) => named(s, args.prefix as string | null))
        .sort()
        .sort((a, b) => Number(starts(b, args.prefix as string | null)) - Number(starts(a, args.prefix as string | null)))
        .map((name, i) => ({ id: i + 1, name, book_count: count((r) => r.tags.includes(name)) }))
      return { items: items.slice(args.offset as number, (args.offset as number) + (args.limit as number)), total: items.length, offset: args.offset }
    }
    case 'list_languages': {
      const counts = new Map<string, number>()
      for (const r of rows) counts.set(r.language, (counts.get(r.language) ?? 0) + 1)
      return [...counts].sort((a, b) => b[1] - a[1])
    }
    case 'book_shelves':
      return [...shelfBooks].filter(([, s]) => s.has(args.id as number)).map(([id]) => id)
    case 'get_reader_settings':
      return readerSettings
    case 'set_reader_settings':
      readerSettings = args.value
      return null
    case 'get_ui_settings':
      return uiSettings
    case 'set_ui_settings':
      uiSettings = args.value
      return null
    case 'set_progress':
      return null
    case 'log_reading': {
      const key = `${args.id}|${args.day}`
      const e = readingLog.get(key) ?? { book: args.id as number, day: args.day as string, seconds: 0, pages: 0 }
      e.seconds += args.seconds as number
      e.pages += args.pages as number
      readingLog.set(key, e)
      return null
    }
    case 'reading_entries':
      return [...readingLog.values()]
        .filter((e) => e.day >= (args.from as string) && e.day <= (args.to as string))
        .sort((a, b) => b.day.localeCompare(a.day) || b.seconds - a.seconds)
        .map((e) => ({ book: rows[e.book - 1], day: e.day, seconds: e.seconds, pages: e.pages }))
    case 'set_reading': {
      const key = `${args.id}|${args.day}`
      if (!args.seconds && !args.pages) readingLog.delete(key)
      else readingLog.set(key, { book: args.id as number, day: args.day as string, seconds: args.seconds as number, pages: args.pages as number })
      return null
    }
    case 'reading_stats':
      return readingStats(args.from as string, args.to as string, args.finishedFrom as number, args.finishedTo as number)
    case 'duplicates':
      return duplicateGroups(args.kind as DuplicateKind)
    case 'health_counts':
      return { unreadable: unreadable.size, missing: missingIds.size }
    case 'problem_books': {
      const ids = [...(args.kind === 'missing' ? missingIds : unreadable.keys())]
      const offset = args.offset as number
      return { items: ids.slice(offset, offset + (args.limit as number)).map(healthBook), total: ids.length, offset }
    }
    case 'forget_books':
      forget(args.ids as number[])
      return (args.ids as number[]).length
    case 'forget_missing': {
      const n = missingIds.size
      forget([...missingIds])
      return n
    }
    case 'trash_books': {
      // With window.__unplugged, the files are on a drive that is not there.
      const ids = args.ids as number[]
      const kept = window.__unplugged ? ids : []
      forget(ids.filter((id) => !kept.includes(id)))
      const failed = kept.map((id) => [mockBook(rows[id - 1], id).path, 'The file is not there. If it is on a drive, connect it and try again; to forget books whose files are gone, use Library health in Settings → Library.'])
      return { removed: ids.length - kept.length, failed, kept }
    }
    case 'reread_books': {
      const ids = (args.ids as number[] | null) ?? [...unreadable.keys()]
      ids.forEach((id) => unreadable.delete(id))
      return { found: ids.length, unchanged: 0, added: 0, updated: ids.length, missing: 0, errors: 0, covers: 0, elapsed_ms: 40, error_samples: [] }
    }
    case 'get_online_metadata':
      return onlineMetadata
    case 'set_online_metadata':
      onlineMetadata = args.on as boolean
      return null
    case 'get_online_authors':
      return onlineAuthors
    case 'set_online_authors':
      onlineAuthors = args.on as boolean
      return null
    case 'author_forget':
      notThis.delete(args.name as string)
      return null
    case 'author_not_this':
      notThis.add(args.name as string)
      return null
    case 'author_info':
    case 'author_photo':
      if (!onlineAuthors) throw { code: 'disabled', message: 'Author photos and biographies are turned off in Settings' }
      if (cmd === 'author_photo') return mockCover(7)
      if (notThis.has(args.name as string)) return { found: null, refused: true }
      return { refused: false, found: {
        source: 'wikipedia', name: args.name, tagline: 'English writer and philologist', born: 1892, died: 1973, birthplace: 'Bloemfontein', country: 'United Kingdom',
        summary: 'John Ronald Reuel Tolkien was an English writer and philologist. He was the author of the high fantasy works The Hobbit and The Lord of the Rings.\n\nFrom 1925 to 1945 he was a professor of Anglo-Saxon at Oxford, and later of English language and literature, a post he held until he retired in 1959. Between them, his books became the base of modern fantasy, and they are still read all over the world in dozens of languages.',
        article: 'https://en.wikipedia.org/wiki/J._R._R._Tolkien', photo: true, photo_author: 'Unknown', photo_licence: 'Public domain', photo_page: 'https://commons.wikimedia.org/', wikidata: 'Q892',
      } }
    case 'get_online_comics':
      return onlineComics
    case 'set_online_comics':
      onlineComics = args.on as boolean
      return null
    case 'embed_plan': {
      const formats = (args.ids as number[]).map((id) => rows[id - 1].format)
      const copy = formats.filter((f) => f === 'cbr').length
      const write = formats.filter((f) => f === 'cbz').length
      return { write, copy, copy_bytes: copy * 300_000_000, skipped: formats.length - copy - write }
    }
    case 'embed_details':
      return embedDetails(args.ids as number[], args.replace as boolean, args.onProgress as { onmessage: (n: number) => void })
    case 'cancel_embed':
      embedStop = true
      return null
    case 'update_metadata':
      editedMetadata.set(args.id as number, args.metadata as Metadata)
      return null
    case 'read_image':
      if (!/\.(jpe?g|png|webp|gif|bmp)$/i.test(args.path as string)) throw { code: 'invalid_argument', message: 'Choose a JPEG, PNG, WebP, GIF or BMP image' }
      return mockCover(77)
    case 'cover_from_file':
      chosenCovers.set(args.id as number, 'user-cover')
      return 'user-cover'
    case 'get_free_sources':
      return freeSources
    case 'set_free_source':
      freeSources = freeSources.filter((s) => s !== args.source).concat(args.on ? [args.source as string] : [])
      return freeSources
    case 'free_search':
    case 'free_details':
    case 'free_cover': {
      const source = args.source as string
      if (!freeSources.includes(source)) throw { code: 'disabled', message: 'This source is turned off in Settings' }
      if (cmd === 'free_search') {
        const q = args.search as { text: string; language: string; topic: string | null; page: number }
        const found = freeBooks(source, q.text, q.page)
        // Every third book is of any topic.
        if (q.topic) return { items: found.items.filter((_, i) => i % 3 === 0), more: false }
        return q.language ? { items: found.items.filter((b) => b.language === q.language), more: false } : found
      }
      const id = args.id as string
      if (cmd === 'free_cover') return mockCover(Number(id))
      const found = [...freeBooks(source, '', 0).items, ...freeBooks(source, '', 1).items].find((b) => b.id === id)!
      if (cmd === 'free_details')
        return {
          ...found,
          languages: [found.language],
          description: 'A story that <b>everyone</b> knows, and few have read.',
          subjects: ['Horror tales', 'Science fiction'],
          rights: 'Public domain in the USA.',
          url: `https://www.gutenberg.org/ebooks/${id}`,
          size: 4_000_000,
          parts: source === 'librivox' ? 22 : 1,
          path: source === 'librivox' && !audioRoots.length ? null : `/home/ana/Books/${found.title}`,
          owned: freeOwned.get(source + id) ?? null,
        }
    }
    case 'md_search':
    case 'md_details':
    case 'md_cover':
    case 'md_apply_cover':
      if (!onlineMetadata) throw { code: 'disabled', message: 'Looking up books online is turned off in Settings' }
      if (cmd === 'md_search') return [...mdSearch(args.title as string, args.author as string), ...(args.comic && onlineComics ? [gcdSearch(args.title as string)] : [])]
      if (cmd === 'md_details' && args.source === 'gcd') return gcdIssue(args.number as string | null)
      if (cmd === 'md_details')
        return args.source === 'openlibrary'
          ? { description: 'A long journey there and back again, told for the first time in full.', subjects: ['Dragons', 'Dwarves', 'Treasure'] }
          : { description: null, subjects: [] }
      if (cmd === 'md_cover') return mockCover([...(args.token as string)].reduce((n, ch) => n + ch.charCodeAt(0), 0))
      chosenCovers.set(args.id as number, `picked-${args.token}`)
      return `picked-${args.token}`
    case 'get_watch_folders':
      return watchFolders
    case 'set_watch_folders':
      watchFolders = args.on as boolean
      return null
    case 'get_ambience_settings':
      return ambienceSettings
    case 'set_ambience_settings':
      ambienceSettings = args.value
      return null
    case 'add_annotation': {
      const a = args.annotation as NewAnnotation
      const note = a.note?.trim() || null
      annotations.push({ ...a, note, id: nextAnnotation, created_at: ++clock, updated_at: clock })
      return nextAnnotation++
    }
    case 'update_annotation': {
      const a = annotations.find((x) => x.id === args.id)
      if (!a) throw { code: 'not_found', message: 'not found' }
      if (args.note !== null && args.note !== undefined) a.note = (args.note as string).trim() || null
      if (args.color) a.color = args.color as string
      a.updated_at = ++clock
      return null
    }
    case 'delete_annotation': {
      const i = annotations.findIndex((x) => x.id === args.id)
      if (i < 0) throw { code: 'not_found', message: 'not found' }
      annotations.splice(i, 1)
      return null
    }
    case 'book_annotations':
      return annotations.filter((a) => a.book_id === args.id).sort((a, b) => a.percent - b.percent || a.id - b.id)
    case 'list_annotations': {
      const q = args.query as AnnotationQuery
      const text = q.text?.trim().toLowerCase()
      const list = annotations
        .filter((a) => (q.book_id ? a.book_id === q.book_id : true))
        .filter((a) => (q.kind ? a.kind === q.kind : true))
        .filter((a) => (q.color ? a.color === q.color : true))
        .filter((a) => (text ? `${a.text} ${a.note ?? ''}`.toLowerCase().includes(text) : true))
        .sort((a, b) => b.created_at - a.created_at)
      const items = list.slice(q.offset, q.offset + q.limit).map((a) => {
        const r = rows[a.book_id - 1]
        return { annotation: a, book_title: r.title, book_authors: r.authors, cover_key: null, format: r.format }
      })
      return { items, total: list.length, offset: q.offset }
    }
    case 'set_cover': {
      const row = rows[(args.id as number) - 1]
      row.has_cover = true
      return `cover-${row.id}`
    }
    case 'books_without_cover':
      // Only when a test asks for it: otherwise every test would render 375 covers.
      if (!(window as unknown as { __mockCoverQueue?: boolean }).__mockCoverQueue) return []
      return rows.filter((r) => r.format === args.format && !r.has_cover).slice(0, args.limit as number).map((r) => r.id)
    case 'comic_pages':
      return Array.from({ length: 7 }, (_, i) => `page-${String(i + 1).padStart(2, '0')}.jpg`)
    case 'list_dictionaries':
      return dictionaries
    case 'define': {
      const word = (args.word as string).toLowerCase().replace(/s$/, '')
      const body = dictionaries.length ? DEFINITIONS[word] : undefined
      return body ? [{ dictionary: dictionaries[0].name, word, body, markup: body.startsWith('<') }] : []
    }
    case 'install_dictionary':
      dictionaries = [...dictionaries, { id: 'new/new.ifo', name: 'Installed Dictionary', word_count: 1000, about: null }]
      return dictionaries
    case 'get_online_dictionaries':
      return onlineDictionaries
    case 'set_online_dictionaries':
      onlineDictionaries = args.on as boolean
      return null
    case 'dictionary_offers': {
      if (!onlineDictionaries) throw { code: 'disabled', message: 'Downloading dictionaries is turned off in Settings' }
      return { offers: DICTIONARY_OFFERS, failed: null }
    }
    case 'watch_downloads':
      showDownloads = (args.onChange as { onmessage: (l: DownloadItem[]) => void }).onmessage
      tellDownloads()
      return null
    case 'add_download': {
      const was = findDownload(args)
      if (was) was.state = 'queued'
      else downloadList.push({ kind: args.kind as DownloadItem['kind'], id: args.id as string, title: args.title as string, total: args.total as number, done: 0, state: 'queued', error: null, book: null })
      tellDownloads()
      return null
    }
    case 'pause_download':
    case 'resume_download': {
      const d = findDownload(args)
      if (d && d.state !== 'done') d.state = cmd === 'pause_download' ? 'paused' : 'queued'
      tellDownloads()
      return null
    }
    case 'remove_download':
      downloadList = downloadList.filter((d) => d !== findDownload(args))
      tellDownloads()
      return null
    case 'clear_downloads':
      downloadList = downloadList.filter((d) => d.state !== 'done')
      tellDownloads()
      return null
    case 'get_online_catalogs':
      return onlineCatalogs
    case 'set_online_catalogs':
      onlineCatalogs = args.on as boolean
      return null
    case 'list_catalogs':
      return catalogList.map(({ password: _, ...c }) => c)
    case 'add_catalog': {
      if (!onlineCatalogs) throw { code: 'disabled', message: 'Catalogs are turned off in Settings' }
      const url = String(args.url).trim()
      if (!url.startsWith(CAT)) throw { code: 'not_found', message: 'Could not reach The catalog: no such server' }
      const c = { id: String(catalogList.length + 1), name: String(args.name).trim() || 'Home library', url, user: (args.user as string) ?? null, password: args.password as string }
      catalogList.push(c)
      return { id: c.id, name: c.name, url: c.url, user: c.user }
    }
    case 'remove_catalog':
      catalogList = catalogList.filter((c) => c.id !== args.id)
      return catalogList.map(({ password: _, ...c }) => c)
    case 'catalog_feed':
      if (!onlineCatalogs) throw { code: 'disabled', message: 'Catalogs are turned off in Settings' }
      return catalogFeed((args.url as string) || CAT)
    case 'catalog_cover':
      return mockCover(Number(String(args.url).split('/').pop()))
    case 'catalog_have':
      return (args.wanted as unknown[]).map(() => null)
    // Tests set window.__update to a version to be found, or 'offline'.
    case 'update_how':
      return 'itself'
    case 'get_check_updates':
      return checkUpdates
    case 'set_check_updates':
      checkUpdates = args.on as boolean
      return null
    case 'update_check': {
      const next = window.__update ?? UPDATE
      return new Promise((resolve, reject) =>
        setTimeout(() => {
          if (next === 'offline') reject({ code: 'offline', message: 'Biblion could not reach GitHub. Check the connection and try again.' })
          else
            resolve(
              next
                ? {
                    version: next,
                    current: '0.3.0',
                    date: 1797900000,
                    notes: null,
                    changes: `## Next\n### New\n- Not out yet.\n## ${next} (1 January 2027)\n### New\n- **Pages that count true.** The number under the page is the chapter's screens.\n### Fixed\n- Quick presses are not lost.\n## 0.3.0 (18 December 2026)\n### New\n- Already here.\n`,
                    how: 'itself',
                  }
                : null,
            )
        }, 150),
      )
    }
    case 'update_install': {
      const progress = args.progress as { onmessage: (p: { done: number; total: number | null }) => void }
      return (async () => {
        for (let done = 0; done <= 4; done++) {
          progress.onmessage({ done: done * 25, total: 100 })
          await new Promise((r) => setTimeout(r, 60))
        }
        return null
      })()
    }
    case 'update_restart':
      return null
    case 'get_online_voices':
      return onlineVoices
    case 'set_online_voices':
      onlineVoices = args.on as boolean
      return null
    case 'voice_status':
      return voiceStatus()
    case 'remove_voice':
      voicePacks.delete(args.id as string)
      return voiceStatus()
    case 'voice_say':
      return sayMock(args.pack as string, args.say as { text: string; voice: string })
    case 'voice_cancel':
    case 'voice_stop':
      return null
    case 'remove_dictionary':
      dictionaries = dictionaries.filter((d) => d.id !== args.id)
      return dictionaries
    case 'annotation_counts':
      return [annotations.filter((a) => a.kind === 'highlight').length, annotations.filter((a) => a.kind === 'bookmark').length]
    case 'analyze_book':
      if (formatOf(args.id as number) === 'audio') return { words: 0, characters: 0, chapters: audioBook().chapters.length, images: 0, reading_minutes: 518 }
      return { words: 98_765, characters: 512_000, chapters: 31, images: 4, reading_minutes: 396 }
    case 'open_folder':
      return null
    case 'data_dir':
      return '/home/reader/.local/share/io.github.3vynia.biblion'
    // File dialogs answer with the path a test put in window.__nextPath.
    case 'plugin:dialog|open':
    case 'plugin:dialog|save': {
      const path = window.__nextPath ?? null
      window.__nextPath = undefined
      return path
    }
    case 'export_backup':
      return { path: args.path, created_at: Math.floor(Date.now() / 1000), size: 48_213, books: 61, progress: 58, annotations: 24, shelves: 2, reading_days: 140 }
    case 'inspect_backup':
      if (!String(args.path).endsWith('.json')) throw { code: 'invalid_backup', message: 'This is not a Biblion backup.' }
      return {
        created_at: Math.floor(Date.now() / 1000) - 3 * 86_400,
        app_version: '0.2.1',
        has_settings: true,
        report: { books: 64, matched: 61, progress: 12, annotations: 9, shelves_created: 1, shelf_books: 4, marks: 2, reading_days: 30, missing_samples: ['Lost Book (Some One)'] },
      }
    case 'restore_backup':
      restoredBackup = { path: args.path as string, settings: args.settings as boolean }
      return { books: 64, matched: 61, progress: 12, annotations: 9, shelves_created: 1, shelf_books: 4, marks: 2, reading_days: 30, missing_samples: ['Lost Book (Some One)'] }
    case 'list_auto_backups':
      return [0, 1].map((i) => ({ path: `/data/backups/biblion-2026-11-${12 - i}.json`, created_at: Math.floor(Date.now() / 1000) - i * 86_400, size: 40_000 + i }))
    case 'backups_dir':
      return '/data/backups'
    case 'get_music':
      return { folder: musicFolder, tracks: musicFolder ? MOCK_TRACKS : [] }
    case 'music_close':
      return null
    case 'music_piece':
      return pieceMock(args.track as number, args.from as number, args.seconds as number)
    case 'instrument':
      return instrumentMock(args.name as string)
    case 'set_music_folder':
      musicFolder = (args.path as string | null) ?? null
      return { folder: musicFolder, tracks: musicFolder ? MOCK_TRACKS : [] }
    case 'get_auto_backup':
      return autoBackup
    case 'set_auto_backup':
      autoBackup = args.on as boolean
      return null
    case 'save_text_file':
      savedFiles.push({ path: args.path as string, contents: args.contents as string })
      return null
    default:
      console.warn('mock: unhandled command', cmd, args)
      return null
  }
}
