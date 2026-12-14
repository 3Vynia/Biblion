// Writes src/licences.json: every third-party package shipped inside Biblion
// with the text of its licence, for the Licences window.
// Run after changing dependencies: pnpm licences
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'

const here = path.resolve(import.meta.dirname, '..')
const root = path.resolve(here, '../..')
const TARGETS = ['x86_64-unknown-linux-gnu', 'x86_64-pc-windows-msvc']
const LICENCE_FILE = /^(un)?licen[cs]e|^copying|^copyright|^notice/i

const texts = []
const textIds = new Map()
/** Stores a text once; many packages share the same one. */
function textId(raw) {
  const text = raw.replace(/\r\n/g, '\n').replace(/[ \t]+$/gm, '').trim()
  if (!textIds.has(text)) {
    textIds.set(text, texts.length)
    texts.push(text)
  }
  return textIds.get(text)
}

const read = (file) => fs.readFileSync(file, 'utf8')

function licenceFiles(dir) {
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isFile() && LICENCE_FILE.test(e.name) && !/\.(rs|toml|json|html)$/i.test(e.name))
    .map((e) => path.join(dir, e.name))
    .sort()
}

/** "MIT OR Apache-2.0" lets us pick: MIT is the shorter notice. */
function chosen(licence, files) {
  const mit = files.filter((f) => /mit/i.test(path.basename(f)))
  const offered = licence.replaceAll('/', ' OR ')
  const isChoice = /\bMIT\b/.test(offered) && /\bOR\b/.test(offered) && !/\bAND\b/.test(offered)
  return isChoice && mit.length ? mit : files
}

// A few crates name their licence but ship no copy of it.
const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`
const BSD3 = `Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`
function standardText(licence, owner) {
  const notice = `Copyright (c) ${owner}`
  if (/\bMIT\b/.test(licence)) return `MIT License\n\n${notice}\n\n${MIT}`
  if (licence === 'BSD-3-Clause') return `BSD 3-Clause License\n\n${notice}\n\n${BSD3}`
  if (licence === 'MPL-2.0') return texts.find((t) => t.startsWith('Mozilla Public License Version 2.0'))
  return null
}

const packages = []
const add = (name, version, licence, url, files) =>
  packages.push({ name, version, licence, url: url ?? null, texts: [...new Set(files.map((f) => textId(read(f))))] })

// ── Rust ─────────────────────────────────────────────────────────────────
const crates = new Map()
for (const target of TARGETS) {
  const meta = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', target], {
      cwd: root,
      maxBuffer: 1 << 28,
      stdio: ['ignore', 'pipe', 'inherit'],
    }),
  )
  const byId = new Map(meta.packages.map((p) => [p.id, p]))
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]))
  const todo = [meta.packages.find((p) => p.name === 'biblion-desktop').id]
  const seen = new Set(todo)
  while (todo.length) {
    const id = todo.pop()
    const p = byId.get(id)
    if (p.source) crates.set(`${p.name}@${p.version}`, p)
    for (const d of nodes.get(id).deps) {
      // What is compiled into the app; build scripts and tests are not.
      if (d.dep_kinds.some((k) => k.kind === null) && !seen.has(d.pkg)) {
        seen.add(d.pkg)
        todo.push(d.pkg)
      }
    }
  }
}
const bareCrates = []
for (const p of crates.values()) {
  const dir = path.dirname(p.manifest_path)
  const licence = p.license ?? 'See the text'
  const files = chosen(licence, licenceFiles(dir))
  if (p.name === 'unrar_sys') files.push(path.join(dir, 'vendor/unrar/license.txt'))
  add(p.name, p.version, licence, p.repository ?? `https://crates.io/crates/${p.name}`, files)
  if (!files.length) bareCrates.push([packages.at(-1), p])
}
// Last, so the MPL text of another crate can be reused.
for (const [entry, p] of bareCrates) {
  const owner = p.authors.map((a) => a.replace(/\s*<.*>/, '')).join(', ') || `the ${p.name} authors`
  const text = standardText(entry.licence, owner)
  if (!text) throw new Error(`${p.name}: no text for ${entry.licence}`)
  entry.texts.push(textId(text))
}

// ── JavaScript ───────────────────────────────────────────────────────────
const modules = path.join(here, 'node_modules')
const npm = (name) => {
  const dir = fs.realpathSync(path.join(modules, name))
  const pkg = JSON.parse(read(path.join(dir, 'package.json')))
  const repo = typeof pkg.repository === 'string' ? pkg.repository : pkg.repository?.url
  return { dir, pkg, url: repo?.replace(/^git\+/, '').replace(/\.git$/, '') }
}
const { dependencies } = JSON.parse(read(path.join(here, 'package.json')))
// Svelte is a build dependency, but its runtime ends up in the app.
for (const name of [...Object.keys(dependencies), 'svelte']) {
  const { dir, pkg, url } = npm(name)
  add(name, pkg.version, pkg.license, url, chosen(pkg.license, licenceFiles(dir)))
}
// pdf.js brings image decoders and fonts with terms of their own.
const pdf = npm('pdfjs-dist')
for (const sub of ['cmaps', 'standard_fonts', 'wasm']) {
  const files = licenceFiles(path.join(pdf.dir, sub))
  add(`pdf.js ${sub.replace('_', ' ')}`, pdf.pkg.version, 'See the texts', pdf.url, files)
}

// ── Vendored ─────────────────────────────────────────────────────────────
const foliate = path.join(here, 'vendor/foliate-js')
add('foliate-js', read(path.join(foliate, 'BIBLION.md')).match(/Commit: (\w{7})/)[1], 'MIT', 'https://github.com/johnfactotum/foliate-js', [path.join(foliate, 'LICENSE')])
// Minified copies inside foliate-js carry no notice; the texts are kept next to them.
add('zip.js (in foliate-js)', '', 'BSD-3-Clause', 'https://github.com/gildas-lormeau/zip.js', [path.join(foliate, 'vendor/LICENSE-zip.js')])
add('fflate (in foliate-js)', '', 'MIT', 'https://github.com/101arrowz/fflate', [path.join(foliate, 'vendor/LICENSE-fflate')])

// Linked into the voice; its crate only has the licence of the bindings.
const onnx = path.join(root, 'crates/biblion-voice/licences')
add('ONNX Runtime', '1.31', 'MIT', 'https://github.com/microsoft/onnxruntime', [path.join(onnx, 'onnxruntime-LICENSE'), path.join(onnx, 'onnxruntime-ThirdPartyNotices.txt')])

packages.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase(), 'en') || a.version.localeCompare(b.version, 'en'))
const out = path.join(here, 'src/licences.json')
fs.writeFileSync(out, JSON.stringify({ packages, texts }, null, 1) + '\n')
console.log(`${packages.length} packages, ${texts.length} texts, ${Math.round(fs.statSync(out).size / 1024)} KB`)
