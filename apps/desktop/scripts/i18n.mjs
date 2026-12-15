// Checks every file of src/locales against the texts in the code.
//   pnpm run i18n          what is missing or left over, per language
//   pnpm run i18n --json   the texts of the code, to start a translation
import { readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { parse } from 'svelte/compiler'

const root = path.resolve(import.meta.dirname, '../src')

/** Texts given to tr, msg and trn, with true for those that have a plural. */
export function textsInCode() {
  const texts = new Map()
  const literal = (node) =>
    node?.type === 'Literal' && typeof node.value === 'string'
      ? node.value
      : node?.type === 'TemplateLiteral' && !node.expressions.length
        ? node.quasis[0].value.cooked
        : null
  const walk = (node) => {
    if (!node || typeof node !== 'object') return
    if (Array.isArray(node)) return node.forEach(walk)
    if (node.type === 'CallExpression') {
      const name = node.callee.name
      const text = name === 'trn' ? literal(node.arguments[2]) : name === 'tr' || name === 'msg' ? literal(node.arguments[0]) : null
      if (text !== null) texts.set(text, name === 'trn')
    }
    for (const key in node) if (key !== 'metadata' && key !== 'loc') walk(node[key])
  }
  for (const file of readdirSync(root, { recursive: true })) {
    if (!/\.(svelte|ts)$/.test(file) || /\.test\.ts$|\.d\.ts$/.test(file) || file.includes('i18n.svelte')) continue
    const code = readFileSync(path.join(root, file), 'utf8')
    walk(parse(file.endsWith('.ts') ? `<script lang="ts">${code}</script>` : code, { modern: true }))
  }
  return texts
}

const holes = (text) => [...new Set(text.match(/\{\w+\}/g) ?? [])].sort().join()

/** Problems of one catalogue, in words. Empty when all is well. */
export function problems(language, catalog, texts) {
  const out = []
  const forms = new Intl.PluralRules(language).resolvedOptions().pluralCategories
  for (const [text, plural] of texts) {
    const found = catalog[text]
    if (found === undefined) out.push(`missing: ${text}`)
    else if (plural !== (typeof found === 'object')) out.push(`${plural ? 'needs' : 'has no'} plural forms: ${text}`)
    else if (plural) {
      // "many" in Spanish, French… is only for round millions; "other" stands in.
      const needed = forms.filter((f) => f !== 'many' || forms.includes('few'))
      for (const f of needed) if (!found[f]) out.push(`no "${f}" form: ${text}`)
      const args = (t) => holes(t.replaceAll('{n}', ''))
      for (const t of Object.values(found)) if (args(t) !== args(text)) out.push(`different {…}: ${text}`)
    } else if (holes(found) !== holes(text)) out.push(`different {…}: ${text}`)
  }
  for (const text of Object.keys(catalog)) if (!texts.has(text)) out.push(`not in the code: ${text}`)
  return out
}

export const catalogs = () =>
  readdirSync(path.join(root, 'locales')).filter((f) => f.endsWith('.json')).map((f) => [path.basename(f, '.json'), JSON.parse(readFileSync(path.join(root, 'locales', f), 'utf8'))])

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const texts = textsInCode()
  if (process.argv.includes('--json')) console.log(JSON.stringify(Object.fromEntries(texts), null, 1))
  else
    for (const [language, catalog] of catalogs()) {
      const found = problems(language, catalog, texts)
      console.log(`${language}: ${texts.size} texts, ${found.length ? `${found.length} problems` : 'all good'}`)
      for (const p of found) console.log(`  ${p}`)
      if (found.length) process.exitCode = 1
    }
}
