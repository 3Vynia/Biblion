// The changelog, read from its Markdown: versions, their sections and items.
// Only what CHANGELOG.md uses is understood: headings, lists, paragraphs,
// **bold**, *italic*, `code`, <kbd> and links.

export interface Release {
  /** "Next" for what is not out yet. */
  version: string
  /** YYYY-MM-DD, when it came out. */
  date: string | null
  intro: string[]
  sections: { title: string; items: string[]; text: string[] }[]
}

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December']

export function parseChangelog(md: string): Release[] {
  const out: Release[] = []
  for (const line of md.split('\n')) {
    const version = /^## (\S+)(?: \((\d{1,2}) (\w+) (\d{4})\))?/.exec(line)
    if (version) {
      const [, v, d, m, y] = version
      const month = MONTHS.indexOf(m ?? '')
      out.push({ version: v, date: d && month >= 0 ? `${y}-${String(month + 1).padStart(2, '0')}-${d.padStart(2, '0')}` : null, intro: [], sections: [] })
      continue
    }
    const release = out.at(-1)
    if (!release) continue
    const section = /^### (.+)/.exec(line)
    if (section) {
      release.sections.push({ title: section[1].trim(), items: [], text: [] })
      continue
    }
    const item = /^- (.+)/.exec(line)
    const last = release.sections.at(-1)
    if (item && last) last.items.push(item[1])
    else if (line.trim()) (last ? last.text : release.intro).push(line.trim())
  }
  return out
}

const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

/** One line of the changelog as safe HTML: only the marks it uses. */
export function inline(text: string): string {
  return escape(text)
    .replace(/&lt;kbd&gt;(.+?)&lt;\/kbd&gt;/g, '<kbd>$1</kbd>')
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
    .replace(/\*(.+?)\*/g, '<em>$1</em>')
    .replace(/\[([^\]]+)\]\((https:\/\/[^)\s]+)\)/g, '<a href="$2" data-external>$1</a>')
}

/** Orders "0.3.10" after "0.3.9"; "Next" and other words come last. */
export function compareVersions(a: string, b: string): number {
  const parts = (v: string) => (/^\d+(\.\d+)*$/.test(v) ? v.split('.').map(Number) : null)
  const x = parts(a)
  const y = parts(b)
  if (!x || !y) return x ? -1 : y ? 1 : 0
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0)
    if (d) return d
  }
  return 0
}

/** The releases after `after`, up to and with `upTo`, the newest first. */
export function releasesBetween(releases: Release[], after: string, upTo: string): Release[] {
  return releases
    .filter((r) => compareVersions(r.version, after) > 0 && compareVersions(r.version, upTo) <= 0)
    .sort((a, b) => compareVersions(b.version, a.version))
}
