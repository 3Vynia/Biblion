// Films site/film/ frame by frame and makes the video with ffmpeg.
//   node site/film/render.mjs en          the whole video, docs/video/biblion-en.mp4
//   node site/film/render.mjs es --at 15,24   only pictures of those moments
// Needs first: the pictures and the sound (FILM=1 playwright test e2e/film.spec.ts
// in apps/desktop), and ffmpeg.
import { spawn } from 'node:child_process'
import { createReadStream, existsSync, mkdirSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { createRequire } from 'node:module'
import { dirname, extname, join, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..')
const { chromium } = createRequire(join(root, 'apps/desktop/package.json'))('@playwright/test')
const lang = process.argv[2] === 'es' ? 'es' : 'en'
const atArg = process.argv.indexOf('--at')
const moments = atArg > 0 ? process.argv[atArg + 1].split(',').map(Number) : null

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.png': 'image/png', '.svg': 'image/svg+xml', '.woff2': 'font/woff2' }
const server = createServer((req, res) => {
  const file = normalize(join(root, decodeURIComponent(new URL(req.url, 'http://x').pathname)))
  if (!file.startsWith(root) || !existsSync(file) || !statSync(file).isFile()) return res.writeHead(404).end()
  res.writeHead(200, { 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' })
  createReadStream(file).pipe(res)
})
await new Promise((r) => server.listen(0, '127.0.0.1', r))
const url = `http://127.0.0.1:${server.address().port}/site/film/index.html?lang=${lang}`

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } })
page.on('pageerror', (e) => console.error('page:', e.message))
await page.goto(url)
await page.evaluate(() => window.film.ready())
const { fps, length } = await page.evaluate(() => ({ fps: window.film.fps, length: window.film.length }))
const frames = fps * length
const out = join(root, 'docs', 'video')
mkdirSync(out, { recursive: true })

if (moments) {
  const scratch = join(root, 'target', 'film')
  const wanted = new Set(moments.map((s) => Math.round(s * fps)))
  const last = Math.max(...wanted)
  for (let n = 0; n <= last; n++) {
    await page.evaluate((n) => window.film.frame(n), n)
    if (wanted.has(n)) {
      const path = join(scratch, `still-${lang}-${(n / fps).toFixed(1)}.jpg`)
      await page.screenshot({ path, type: 'jpeg', quality: 88 })
      console.log(path)
    }
  }
} else {
  const sound = join(root, 'target', 'film', 'sound.webm')
  const video = join(out, `biblion-${lang}.mp4`)
  // The sound starts a little in, once the band is playing; it comes in
  // and goes out softly.
  const ffmpeg = spawn(
    'ffmpeg',
    [
      ['-y', '-v', 'error', '-f', 'image2pipe', '-framerate', fps, '-c:v', 'mjpeg', '-i', '-'],
      ['-i', sound],
      ['-filter_complex', `[1:a]atrim=start=1.5:duration=${length},asetpts=PTS-STARTPTS,afade=t=in:d=2.5,afade=t=out:st=${length - 4}:d=4[a]`],
      ['-map', '0:v', '-map', '[a]', '-c:v', 'libx264', '-preset', 'slow', '-crf', '21', '-pix_fmt', 'yuv420p', '-tune', 'film'],
      ['-c:a', 'aac', '-b:a', '160k', '-movflags', '+faststart', '-shortest', video],
    ]
      .flat()
      .map(String),
    { stdio: ['pipe', 'inherit', 'inherit'] },
  )
  const done = new Promise((r, j) => ffmpeg.on('close', (c) => (c ? j(new Error(`ffmpeg ${c}`)) : r())))
  const started = Date.now()
  for (let n = 0; n < frames; n++) {
    await page.evaluate((n) => window.film.frame(n), n)
    const jpeg = await page.screenshot({ type: 'jpeg', quality: 94 })
    if (!ffmpeg.stdin.write(jpeg)) await new Promise((r) => ffmpeg.stdin.once('drain', r))
    if (n === Math.round(4.6 * fps)) await page.screenshot({ path: join(out, `poster-${lang}.jpg`), type: 'jpeg', quality: 82 })
    if (n % (fps * 5) === 0) console.log(`${lang} ${n / fps}s of ${length}s, ${Math.round((Date.now() - started) / 1000)}s so far`)
  }
  ffmpeg.stdin.end()
  await done
  console.log(video)
}
await browser.close()
server.close()
