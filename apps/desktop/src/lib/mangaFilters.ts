// A source's filters: read from the engine's answer, kept as plain values,
// and sent back as the changes from their defaults.
import type { MangaFilter, TriState } from './types'

/** The GraphQL to ask a source for its filters (groups hold one level). */
const LEAF = `
  __typename
  ... on HeaderFilter { name }
  ... on SeparatorFilter { name }
  ... on SelectFilter { name values selectDefault: default }
  ... on TextFilter { name textDefault: default }
  ... on CheckBoxFilter { name checkDefault: default }
  ... on TriStateFilter { name triDefault: default }
  ... on SortFilter { name values sortDefault: default { index ascending } }`
export const FILTERS_QUERY = `query ($id: LongString!) { source(id: $id) { filters { ${LEAF} ... on GroupFilter { name filters { ${LEAF} } } } } }`

type Raw = Record<string, unknown> & { __typename: string; name: string }

export function readFilters(raw: Raw[]): MangaFilter[] {
  return raw.map((f): MangaFilter => {
    switch (f.__typename) {
      case 'SelectFilter':
        return { kind: 'select', name: f.name, values: f.values as string[], default: (f.selectDefault as number) ?? 0 }
      case 'TextFilter':
        return { kind: 'text', name: f.name, default: (f.textDefault as string) ?? '' }
      case 'CheckBoxFilter':
        return { kind: 'check', name: f.name, default: !!f.checkDefault }
      case 'TriStateFilter':
        return { kind: 'tri', name: f.name, default: (f.triDefault as TriState) ?? 'IGNORE' }
      case 'SortFilter':
        return { kind: 'sort', name: f.name, values: f.values as string[], default: (f.sortDefault as { index: number; ascending: boolean } | null) ?? null }
      case 'GroupFilter':
        return { kind: 'group', name: f.name, filters: readFilters((f.filters as Raw[]) ?? []) }
      case 'SeparatorFilter':
        return { kind: 'separator', name: f.name }
      default:
        return { kind: 'header', name: f.name }
    }
  })
}

/** What the user set: one value for each filter, nested for groups. */
export type FilterValue = number | string | boolean | TriState | { index: number; ascending: boolean } | null | FilterValue[]

export function defaults(filters: MangaFilter[]): FilterValue[] {
  return filters.map((f) => {
    switch (f.kind) {
      case 'group':
        return defaults(f.filters)
      case 'header':
      case 'separator':
        return null
      default:
        return f.default
    }
  })
}

export interface FilterChange {
  position: number
  selectState?: number
  textState?: string
  checkBoxState?: boolean
  triState?: TriState
  sortState?: { index: number; ascending: boolean }
  groupChange?: FilterChange
}

const same = (a: FilterValue, b: FilterValue) => JSON.stringify(a) === JSON.stringify(b)

/** Only what differs from the defaults is sent. */
export function changes(filters: MangaFilter[], values: FilterValue[]): FilterChange[] {
  const out: FilterChange[] = []
  filters.forEach((f, position) => {
    const v = values[position]
    if (f.kind === 'group') {
      for (const inner of changes(f.filters, v as FilterValue[])) out.push({ position, groupChange: inner })
      return
    }
    if (f.kind === 'header' || f.kind === 'separator' || same(v, (f as { default: FilterValue }).default)) return
    if (f.kind === 'select') out.push({ position, selectState: v as number })
    else if (f.kind === 'text') out.push({ position, textState: v as string })
    else if (f.kind === 'check') out.push({ position, checkBoxState: v as boolean })
    else if (f.kind === 'tri') out.push({ position, triState: v as TriState })
    else if (f.kind === 'sort' && v) out.push({ position, sortState: v as { index: number; ascending: boolean } })
  })
  return out
}

/** How many filters are set, to show on the button. */
export const countChanges = (filters: MangaFilter[], values: FilterValue[]) => changes(filters, values).length
