import { describe, expect, it } from 'vitest'
import { applyChanges, authorsFromSeries, issueNumber, mergeAnswers, proposedChanges, rankCandidates, searchForms, titleLikeness, type FieldId } from './metadataMatch'
import type { MdCandidate, Metadata, SourceResults } from './types'

const meta = (m: Partial<Metadata> = {}): Metadata => ({
  title: 'The hobbit',
  authors: [],
  series: null,
  series_index: null,
  publisher: 'Allen & Unwin',
  language: 'en',
  isbn: null,
  published: null,
  description: null,
  tags: ['Fantasy'],
  page_count: 310,
  ...m,
})

const hobbit: MdCandidate = {
  source: 'openlibrary',
  key: '/works/OL27482W',
  kind: null,
  alt_titles: [],
  volumes: null,
  description: null,
  url: null,
  title: 'The Hobbit',
  subtitle: 'or There and Back Again',
  authors: ['Tolkien, J.R.R.'],
  year: 1937,
  publishers: [],
  isbn: null,
  cover: 'ol:1',
  languages: ['en'],
  pages: 310,
  editions: 482,
  subjects: ['fantasy', 'Dragons', 'Hobbits'],
}

describe('proposed changes', () => {
  it('suggests filling what is empty and leaves the rest unticked', () => {
    const changes = proposedChanges(meta(), hobbit, { description: 'A tale.', subjects: ['Fantasy', 'Dragons', 'Dwarves'] })
    const by = Object.fromEntries(changes.map((c) => [c.field, c]))
    // Only the case differs: not a change.
    expect(by.title).toBeUndefined()
    expect(by.subtitle.suggested).toBe(true)
    expect(by.authors).toMatchObject({ next: 'Tolkien, J.R.R.', suggested: true })
    expect(by.published).toMatchObject({ next: '1937', suggested: true })
    expect(by.description).toMatchObject({ next: 'A tale.', suggested: true })
    // Work subjects win over search ones; the book's own are not repeated.
    expect(by.tags).toMatchObject({ added: ['Dragons', 'Dwarves'], suggested: false })
  })

  it('never pre-ticks replacing what the book already has', () => {
    const m = meta({ title: 'Hobbit (illustrated)', authors: ['J. R. R. Tolkien'], published: '1966-01-01', description: 'Mine.' })
    const changes = proposedChanges(m, hobbit, { description: 'Theirs.', subjects: [] })
    for (const c of changes.filter((c) => c.field !== 'subtitle')) expect(c.suggested, c.field).toBe(false)
    expect(proposedChanges(meta({ published: '1937-09-21' }), hobbit, null).some((c) => c.field === 'published')).toBe(false)
  })

  it('applies only the chosen fields, keeping author names whole', () => {
    const m = meta()
    const changes = proposedChanges(m, hobbit, { description: 'A tale.', subjects: ['Dragons'] })
    const out = applyChanges(m, changes, new Set<FieldId>(['authors', 'tags']))
    expect(out.authors).toEqual(['Tolkien, J.R.R.'])
    expect(out.tags).toEqual(['Fantasy', 'Dragons'])
    expect(out.description).toBeNull()
    expect(out.publisher).toBe('Allen & Unwin')
    expect(m.tags).toEqual(['Fantasy'])
  })
})

describe('results from every source', () => {
  const c = (source: string, title: string, extra: Partial<MdCandidate> = {}): MdCandidate => ({ ...hobbit, source, key: title, title, cover: null, authors: [], ...extra })
  const results = (r: Record<string, MdCandidate[]>): SourceResults[] =>
    Object.entries(r).map(([source, candidates]) => ({ source, label: source, candidates, error: null }))

  it('puts the closest title first, whatever its source', () => {
    const list = rankCandidates(
      results({
        openlibrary: [c('openlibrary', 'Solo Leveling Companion'), c('openlibrary', 'Leveling Up Your Life')],
        anilist: [c('anilist', 'Na Honjaman Level Up', { alt_titles: ['Solo Leveling'], kind: 'Manhwa' })],
      }),
      'Solo Leveling',
      '',
    )
    expect(list.map((x) => x.source)).toEqual(['anilist', 'openlibrary', 'openlibrary'])
  })

  it('prefers a shared author, then a cover', () => {
    const list = rankCandidates(
      results({ a: [c('a', 'Crossed'), c('a', 'Crossed', { cover: 'x' }), c('a', 'Crossed', { authors: ['Garth Ennis'] })] }),
      'Crossed',
      'Ennis',
    )
    expect(list.map((x) => [x.authors.length, x.cover])).toEqual([
      [1, null],
      [0, 'x'],
      [0, null],
    ])
  })

  it('compares titles by their words', () => {
    expect(titleLikeness('The Hobbit', 'the hobbit!')).toBe(1)
    expect(titleLikeness('Crossed', 'Badlands')).toBe(0)
    expect(titleLikeness('', 'x')).toBe(0)
  })

  it('offers the kind of book as a subject', () => {
    const manhwa = { ...hobbit, kind: 'Manhwa', subjects: ['Action', 'manhwa'] }
    const tags = proposedChanges(meta({ tags: [] }), manhwa, null).find((x) => x.field === 'tags')
    expect(tags?.added).toEqual(['Manhwa', 'Action'])
  })
})

describe('what is searched', () => {
  it('leaves out the volume and the edition', () => {
    expect(searchForms('Blame! Master Edition Tomo 1', 'Blame! Master Edition')).toEqual(['Blame! Master Edition', 'Blame!'])
    expect(searchForms('Crossed - Badlands 075', 'Crossed - Badlands')).toEqual(['Crossed - Badlands'])
    expect(searchForms('Crossed - Wish You Were Here 06b', 'Crossed - Wish You Were Here')).toEqual(['Crossed - Wish You Were Here'])
    expect(searchForms('One Piece v03 (2011) [Digital]')).toEqual(['One Piece'])
    expect(searchForms('Berserk #12')).toEqual(['Berserk'])
    expect(searchForms('Akira Vol. 3 - Edición Deluxe')).toEqual(['Akira'])
    expect(searchForms('Monster: Edición Kanzenban')).toEqual(['Monster: Edición Kanzenban', 'Monster'])
  })

  it('leaves other titles alone', () => {
    for (const t of ['Fahrenheit 451', '20th Century Boys', 'Catch-22', 'The Book Thief', 'Volume', 'Tomo 1', '1984', 'Slam Dunk', 'La edición', 'V de Vendetta'])
      expect(searchForms(t)).toEqual([t])
    expect(searchForms('')).toEqual([])
  })

  it('keeps what each source found first', () => {
    const r = (source: string, n: number, error: string | null = null): SourceResults => ({ source, label: source, error, candidates: Array.from({ length: n }, () => hobbit) })
    const merged = mergeAnswers([r('a', 2), r('b', 0)], [r('a', 5), r('b', 3)])
    expect(merged.map((x) => x.candidates.length)).toEqual([2, 3])
    expect(mergeAnswers([r('a', 0)], [r('a', 0, 'offline')])[0].error).toBeNull()
  })
})

describe('names written otherwise', () => {
  it('tries the folder when it is nearly the same name', () => {
    const path = '/c/Comics/Leviathan/Leviatán - 01-10.pdf'
    expect(searchForms('Leviatán 01-10', 'Leviatán', path)).toEqual(['Leviatán', 'Leviathan'])
    expect(searchForms('Leviatán 01-10', 'Leviatán', '/c/Comics/Leviatan/x.pdf')).toEqual(['Leviatán'])
    expect(searchForms('Dune', null, '/b/Frank Herbert/Dune.epub')).toEqual(['Dune'])
    expect(searchForms('It', null, '/b/In/It.epub')).toEqual(['It'])
  })
})

describe('issues of a comic', () => {
  it('borrows the authors of its neighbours only when they agree', () => {
    const issue = (index: number, ...authors: string[]) => ({ id: index, index, authors })
    const same = [issue(1, 'Matt Kindt', 'Ron Garney'), issue(2, 'Ron Garney', 'Matt Kindt'), issue(3), issue(5, 'Matt Kindt', 'Ron Garney')]
    expect(authorsFromSeries(3, same)).toEqual(['Ron Garney', 'Matt Kindt'])
    expect(authorsFromSeries(12, same)).toEqual(['Matt Kindt', 'Ron Garney'])
    // A series that changes hands.
    const mixed = [issue(1, 'Garth Ennis'), issue(3, 'Garth Ennis'), issue(4, 'Jamie Delano'), issue(6, 'Garth Ennis')]
    expect(authorsFromSeries(2, mixed)).toEqual(['Garth Ennis'])
    expect(authorsFromSeries(5, mixed)).toEqual([])
    expect(authorsFromSeries(9, mixed)).toEqual([])
    expect(authorsFromSeries(2, [issue(1, 'Garth Ennis')])).toEqual([])
    expect(authorsFromSeries(null, same)).toEqual([])
  })

  it('finds the number in the series or in the title', () => {
    expect(issueNumber(meta({ series_index: 75 }))).toBe('75')
    expect(issueNumber(meta({ title: 'Crossed - Badlands 075 (2015)' }))).toBe('75')
    expect(issueNumber(meta({ title: 'Superman #0' }))).toBe('0')
    expect(issueNumber(meta({ title: 'Watchmen' }))).toBe(null)
  })

  it('takes people and date from the issue, not from the series', () => {
    const series = { ...hobbit, source: 'gcd', title: 'Crossed', subtitle: null, authors: [], year: 2008, issues: 10, publishers: ['Avatar Press'], subjects: [] }
    const bare = meta({ title: 'Crossed 02', publisher: null, tags: [] })
    const issue = { description: null, subjects: ['Horror'], authors: ['Garth Ennis'], published: '2008-11' }
    expect(proposedChanges(bare, series, null).map((c) => c.field)).toEqual(['publisher'])
    const changes = proposedChanges(bare, series, issue)
    const out = applyChanges(bare, changes, new Set(changes.map((c) => c.field)))
    expect(out).toMatchObject({ title: 'Crossed 02', authors: ['Garth Ennis'], published: '2008-11', publisher: 'Avatar Press' })
    expect(proposedChanges(out, series, issue)).toEqual([])
  })
})
