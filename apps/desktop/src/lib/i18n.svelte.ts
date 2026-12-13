// The interface in several languages. The English text is the key: it stays
// readable in the code, and is what shows when a translation is missing.
// Each language is one file in src/locales, shipped with the app and loaded
// only when used. `pnpm run i18n` checks them against the code.

export type Plural = Partial<Record<Intl.LDMLPluralRule, string>>
export type Catalog = Record<string, string | Plural>
type Args = Record<string, string | number>

/** Every language with a file in src/locales, by its own name. */
export const LANGUAGES: { code: string; name: string }[] = [
  { code: 'en', name: 'English' },
  { code: 'es', name: 'Español' },
]

const files = import.meta.glob<Catalog>('../locales/*.json', { import: 'default' })
const REMEMBERED = 'biblion-language'

/** The first language of the list Biblion speaks ("es-CO" counts as "es"). */
export function bestLanguage(wanted: readonly string[]): string {
  for (const w of wanted) {
    const code = w.toLowerCase().split('-')[0]
    if (LANGUAGES.some((l) => l.code === code)) return code
  }
  return 'en'
}

class I18n {
  /** The language on screen. */
  language = $state('en')
  #catalog = $state.raw<Catalog>({})
  #request = 0

  /** For numbers and dates: keeps the region of the system when it matches. */
  get locale(): string {
    if (this.language === 'en') return 'en-US'
    const system = typeof navigator === 'undefined' ? [] : navigator.languages
    return system.find((l) => l.toLowerCase().split('-')[0] === this.language) ?? this.language
  }

  /** Switches to a language, or to the system's with "system". */
  async use(choice: string) {
    const language = choice === 'system' ? bestLanguage(navigator.languages) : bestLanguage([choice])
    const request = ++this.#request
    const catalog = language === 'en' ? {} : await files[`../locales/${language}.json`]()
    if (request !== this.#request) return // another choice came later
    this.#catalog = catalog
    this.language = language
    document.documentElement.lang = language
    try {
      localStorage.setItem(REMEMBERED, choice)
    } catch {
      // Only means one blink of English at the next start.
    }
  }

  /** The last choice, so the window opens in its language from the first frame. */
  remembered(): string {
    try {
      return localStorage.getItem(REMEMBERED) ?? 'system'
    } catch {
      return 'system'
    }
  }

  find(key: string): string | Plural | undefined {
    return Object.hasOwn(this.#catalog, key) ? this.#catalog[key] : undefined
  }
}

export const i18n = new I18n()

const fill = (text: string, args?: Args) => (args ? text.replace(/\{(\w+)\}/g, (all, name) => (name in args ? String(args[name]) : all)) : text)

/**
 * Translates a text. `{name}` takes the value of that argument. What follows
 * "||" is never shown: it tells apart equal English texts ("Read||mood").
 */
export function tr(text: string, args?: Args): string {
  const found = i18n.find(text)
  return fill(typeof found === 'string' ? found : text.split('||')[0], args)
}

/** Translates a text that depends on a number, written `{n}` in it. */
export function trn(n: number, one: string, many: string, args?: Args): string {
  const found = i18n.find(many)
  const all = { n: formatNumber(n), ...args }
  if (found && typeof found === 'object') {
    const text = found[new Intl.PluralRules(i18n.language).select(n)] ?? found.other
    if (text) return fill(text, all)
  }
  return fill((n === 1 ? one : many).split('||')[0], all)
}

/** Marks a text kept in a constant; it is translated with `tr` where shown. */
export const msg = <T extends string>(text: T): T => text

export const formatNumber = (n: number, options?: Intl.NumberFormatOptions) => n.toLocaleString(i18n.locale, options)

/** "a, b and c". */
export const formatList = (items: string[]) => new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(items)
