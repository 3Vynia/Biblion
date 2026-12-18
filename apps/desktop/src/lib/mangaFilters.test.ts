import { describe, expect, it } from 'vitest'
import { changes, defaults, readFilters } from './mangaFilters'

const raw = [
  { __typename: 'HeaderFilter', name: 'Note' },
  { __typename: 'SelectFilter', name: 'Type', values: ['All', 'Manhwa', 'Manga'], selectDefault: 0 },
  { __typename: 'SortFilter', name: 'Order', values: ['Popular', 'Latest'], sortDefault: { index: 0, ascending: false } },
  {
    __typename: 'GroupFilter',
    name: 'Genres',
    filters: [
      { __typename: 'TriStateFilter', name: 'Action', triDefault: 'IGNORE' },
      { __typename: 'TriStateFilter', name: 'Romance', triDefault: 'IGNORE' },
    ],
  },
  { __typename: 'CheckBoxFilter', name: 'Completed', checkDefault: false },
]

describe('manga filters', () => {
  it('sends only what the user changed, groups by position', () => {
    const filters = readFilters(raw)
    expect(filters.map((f) => f.kind)).toEqual(['header', 'select', 'sort', 'group', 'check'])
    const v = defaults(filters)
    expect(changes(filters, v)).toEqual([])
    v[1] = 1
    ;(v[3] as string[])[1] = 'EXCLUDE'
    v[4] = true
    expect(changes(filters, v)).toEqual([
      { position: 1, selectState: 1 },
      { position: 3, groupChange: { position: 1, triState: 'EXCLUDE' } },
      { position: 4, checkBoxState: true },
    ])
  })
})
