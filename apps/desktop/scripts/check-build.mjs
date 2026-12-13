// Checks the built interface: every style sheet must be asked for by the page
// or by the script that loads its part, or that part would open without styles.
import fs from 'node:fs'
import path from 'node:path'

const assets = path.resolve('dist/assets')
const files = fs.readdirSync(assets)
const text = [path.resolve('dist/index.html'), ...files.filter((f) => f.endsWith('.js')).map((f) => path.join(assets, f))].map((f) => fs.readFileSync(f, 'utf8')).join('\n')
const unused = files.filter((f) => f.endsWith('.css') && !text.includes(f))

if (unused.length) {
  console.error(`These style sheets are never loaded: ${unused.join(', ')}`)
  process.exit(1)
}
console.log('every style sheet is loaded')
