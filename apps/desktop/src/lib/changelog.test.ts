import { describe, expect, it } from 'vitest'
import en from '../../../../CHANGELOG.md?raw'
import es from '../locales/changelog.es.md?raw'
import { inline, parseChangelog } from './changelog'

describe('changelog', () => {
  it('reads versions, dates and sections', () => {
    const r = parseChangelog('# Changelog\n\n## Next\n\n### New\n\n- One\n- Two\n\n## 0.1.0 (14 November 2026)\n\nThe first release.\n')
    expect(r).toEqual([
      { version: 'Next', date: null, intro: [], sections: [{ title: 'New', items: ['One', 'Two'], text: [] }] },
      { version: '0.1.0', date: '2026-11-14', intro: ['The first release.'], sections: [] },
    ])
  })

  it('keeps only the marks it knows', () => {
    expect(inline('**A** *b* `c` <kbd>L</kbd> <img src=x> [d](https://e.org)')).toBe(
      '<strong>A</strong> <em>b</em> <code>c</code> <kbd>L</kbd> &lt;img src=x&gt; <a href="https://e.org" data-external>d</a>',
    )
    expect(inline('[x](javascript:alert(1))')).not.toContain('<a')
  })

  it('has the same versions and sections in Spanish', () => {
    const shape = (md: string) => parseChangelog(md).map((r) => [r.version, r.date, r.sections.map((s) => [s.title, s.items.length])])
    expect(shape(es)).toEqual(shape(en))
  })
})
