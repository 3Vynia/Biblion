// Builds Biblion's web page in English (docs/index.html) and Spanish
// (docs/es/index.html) from one template, so both say the same.
// Run: node site/build.mjs
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const docs = join(here, '..', 'docs')
const version = JSON.parse(readFileSync(join(here, '..', 'apps', 'desktop', 'package.json'), 'utf8')).version
const SITE = 'https://3vynia.github.io/Biblion/'
const REPO = 'https://github.com/3Vynia/Biblion'
const DOWNLOAD = `${REPO}/releases/latest`

const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
// Text may carry *emphasis*, in the page's own italic.
const text = (s) => esc(s).replace(/\*(.+?)\*/g, '<em>$1</em>')

const PAGES = {
  en: {
    lang: 'en',
    path: '',
    other: { lang: 'es', path: 'es/', name: 'Español' },
    title: 'Biblion: your library, on your computer',
    description: 'A free, private reader and library manager for books, comics and audiobooks, for Windows and Linux. Fast with huge libraries, natural voices that read aloud, a reading ambience, no account.',
    nav: { download: 'Download', code: 'Source code' },
    hero: {
      title: 'A night with your books.',
      lede: 'Biblion keeps your books, comics and audiobooks on your computer and reads them with you. It stays fast with a hundred thousand books, it has no account, and it is free.',
      download: 'Download for Windows or Linux',
      code: 'See the source',
      note: `Version ${version}. Nothing to sign up for, nothing sent anywhere.`,
      alt: 'Biblion at home: the book being read, the ones in progress and the latest added',
    },
    film: { title: 'One night, in a minute.', label: 'A minute-long video of Biblion through one night, with the sound of its rainy library ambience' },
    hours: [
      {
        at: '22:00',
        title: 'Every book in its place.',
        body: 'Point Biblion at your folders once. It reads every title, author, series and cover, and after that it opens in a moment and notices new books by itself. Pick a hundred at once to tidy them, rename their files or copy them to a USB drive, and undo what you change.',
        img: 'library.png',
        alt: 'The cover grid, with the details of Dune open on the side',
      },
      {
        at: '23:00',
        title: 'Read the way you like.',
        body: 'EPUB, PDF, comics, manga, DjVu, Word and more, in one reader. Your font, your margins, your colours, sepia at night. Highlight a line, write in the margin, find it again later with everything else you noted.',
        img: 'reader.png',
        alt: 'Frankenstein open in the sepia theme, two pages side by side',
      },
      {
        at: '00:00',
        title: 'Close your eyes and listen.',
        body: 'A natural voice reads any book to you and turns the pages, made on your computer so your books never leave it. Audiobooks spin as a disc or a cassette, remember where you stopped, and fall asleep with you.',
        img: 'audiobook.png',
        alt: 'An audiobook of Frankenstein playing, shown as a CD with its chapters',
      },
      {
        at: '01:00',
        title: 'Let it rain.',
        body: 'Recorded piano, harp, cello and guitar play music written as you read, and it never repeats. Add rain, a fire or a night train, and let it all fade out when you put the book down.',
        img: 'ambience.png',
        alt: 'The ambience panel with the Rainy library scene playing',
      },
      {
        at: '02:00',
        title: 'One more chapter.',
        body: 'When you want something new, Biblion can bring it: classics from Project Gutenberg, audiobooks from LibriVox, manga from the sources you choose, or the catalogs of your own server. Everything starts switched off, until you turn it on.',
        img: 'free.png',
        alt: 'Free books from Project Gutenberg, the most popular first',
      },
      {
        at: '03:00',
        title: 'Every word explained.',
        body: 'Select a word and Biblion explains it with dictionaries that work offline, in its own language or yours. It finds the word from its other forms: “they said” leads to *say*.',
        img: 'dictionaries.png',
        alt: 'Dictionaries to download, by language',
      },
      {
        at: '04:00',
        title: 'The nights add up.',
        body: 'See how much you read each day, each month and each year, keep a streak, and set goals for books a year or minutes a day. A book left open all night can be put right.',
        img: 'stats.png',
        alt: 'Reading statistics for the month, as a calendar',
      },
    ],
    privacy: {
      at: '05:00',
      title: 'Nothing leaves the room.',
      body: 'Biblion works offline. It has no account and sends no usage data. Whatever needs the internet, from looking up a word to downloading a voice, stays off until you turn it on, and says what it sends.',
      points: ['No account, ever.', 'No usage data, ever.', 'Every online service off until you ask.', 'Updates signed, so only Biblion’s are installed.'],
    },
    contents: {
      title: 'Also in Biblion',
      items: [
        ['Library health: duplicates, broken and missing files', 'Library'],
        ['Backups of progress, notes and collections, daily', 'Library'],
        ['Book details from Open Library, AniList and comics.org', 'Library'],
        ['Collections, series, authors and subjects', 'Library'],
        ['Highlights, notes and bookmarks in PDF and comics', 'Reading'],
        ['Touchpad and mouse gestures', 'Reading'],
        ['Keyboard shortcuts for everything', 'Reading'],
        ['Light and dark, with your accent colour', 'Looks'],
        ['English and Spanish', 'Looks'],
        ['Updates from inside the app', 'Looks'],
      ],
    },
    dawn: {
      at: '07:00',
      title: 'Good morning.',
      body: 'Biblion is free, for Windows 10 and 11 and for Linux (Ubuntu 24.04, Debian 13, Fedora 40 and newer).',
      download: 'Download Biblion',
      code: 'See the source',
      smartscreen: 'The Windows installer is not signed yet: if Windows warns you, choose More info, then Run anyway.',
    },
    footer: 'Made by Crystal. Biblion is not affiliated with the services it can connect to. The book covers in the pictures are drawn by Biblion for the demonstration.',
    clockLabel: 'The hour of the night, as you scroll',
  },
  es: {
    lang: 'es',
    path: 'es/',
    other: { lang: 'en', path: '', name: 'English' },
    title: 'Biblion: tu biblioteca, en tu ordenador',
    description: 'Un lector y gestor de bibliotecas gratis y privado para libros, cómics y audiolibros, para Windows y Linux. Rápido con bibliotecas enormes, voces naturales que leen en voz alta, un ambiente para leer, sin cuenta.',
    nav: { download: 'Descargar', code: 'Código' },
    hero: {
      title: 'Una noche con tus libros.',
      lede: 'Biblion guarda tus libros, cómics y audiolibros en tu ordenador y los lee contigo. Sigue siendo rápido con cien mil libros, no tiene cuenta y es gratis.',
      download: 'Descargar para Windows o Linux',
      code: 'Ver el código',
      note: `Versión ${version}. Sin registrarte y sin enviar nada a ninguna parte.`,
      alt: 'Biblion en el inicio: el libro que se está leyendo, los que van a medias y los últimos añadidos',
    },
    film: { title: 'Una noche, en un minuto.', label: 'Un vídeo de un minuto de Biblion a lo largo de una noche, con el sonido de su ambiente de biblioteca lluviosa' },
    hours: [
      {
        at: '22:00',
        title: 'Cada libro en su sitio.',
        body: 'Indica a Biblion tus carpetas una vez. Lee cada título, autor, serie y portada, y después se abre en un momento y ve los libros nuevos por sí solo. Elige cien a la vez para ordenarlos, renombrar sus archivos o copiarlos a un USB, y deshaz lo que cambies.',
        img: 'library.png',
        alt: 'La cuadrícula de portadas, con los detalles de Dune abiertos al lado',
      },
      {
        at: '23:00',
        title: 'Lee como te guste.',
        body: 'EPUB, PDF, cómics, manga, DjVu, Word y más, en un solo lector. Tu letra, tus márgenes, tus colores, sepia por la noche. Subraya una línea, escribe en el margen y encuéntralo después con todo lo que anotaste.',
        img: 'reader.png',
        alt: 'Frankenstein abierto con el tema sepia, dos páginas juntas',
      },
      {
        at: '00:00',
        title: 'Cierra los ojos y escucha.',
        body: 'Una voz natural te lee cualquier libro y pasa las páginas; se crea en tu ordenador, así que tus libros nunca salen de él. Los audiolibros giran como un disco o una casete, recuerdan dónde paraste y se duermen contigo.',
        img: 'audiobook.png',
        alt: 'Un audiolibro de Frankenstein sonando, como un CD con sus capítulos',
      },
      {
        at: '01:00',
        title: 'Que llueva.',
        body: 'Piano, arpa, chelo y guitarra grabados tocan música compuesta mientras lees, y nunca se repite. Añade lluvia, una chimenea o un tren nocturno, y deja que todo se apague cuando dejes el libro.',
        img: 'ambience.png',
        alt: 'El panel del ambiente con la escena Biblioteca lluviosa sonando',
      },
      {
        at: '02:00',
        title: 'Un capítulo más.',
        body: 'Cuando quieras algo nuevo, Biblion puede traerlo: clásicos de Project Gutenberg, audiolibros de LibriVox, manga de las fuentes que elijas o los catálogos de tu propio servidor. Todo empieza apagado, hasta que lo enciendas.',
        img: 'free.png',
        alt: 'Libros gratis de Project Gutenberg, los más populares primero',
      },
      {
        at: '03:00',
        title: 'Cada palabra, explicada.',
        body: 'Selecciona una palabra y Biblion te la explica con diccionarios que funcionan sin conexión, en su idioma o en el tuyo. La encuentra aunque esté conjugada: «dijeron» lleva a *decir*.',
        img: 'dictionaries.png',
        alt: 'Diccionarios para descargar, por idioma',
      },
      {
        at: '04:00',
        title: 'Las noches suman.',
        body: 'Mira cuánto lees cada día, cada mes y cada año, mantén una racha y ponte metas de libros al año o minutos al día. Un libro que se quedó abierto toda la noche se puede corregir.',
        img: 'stats.png',
        alt: 'Estadísticas de lectura del mes, como un calendario',
      },
    ],
    privacy: {
      at: '05:00',
      title: 'Nada sale de la habitación.',
      body: 'Biblion funciona sin conexión. No tiene cuenta y no envía datos de uso. Lo que necesita internet, desde buscar una palabra hasta descargar una voz, está apagado hasta que lo enciendas, y dice qué envía.',
      points: ['Sin cuenta, nunca.', 'Sin datos de uso, nunca.', 'Cada servicio en línea, apagado hasta que lo pidas.', 'Actualizaciones firmadas, para instalar solo las de Biblion.'],
    },
    contents: {
      title: 'También en Biblion',
      items: [
        ['Salud de la biblioteca: duplicados, archivos dañados y perdidos', 'Biblioteca'],
        ['Copias de seguridad diarias del progreso, notas y colecciones', 'Biblioteca'],
        ['Detalles de libros desde Open Library, AniList y comics.org', 'Biblioteca'],
        ['Colecciones, series, autores y temas', 'Biblioteca'],
        ['Subrayados, notas y marcadores en PDF y cómics', 'Lectura'],
        ['Gestos de touchpad y ratón', 'Lectura'],
        ['Atajos de teclado para todo', 'Lectura'],
        ['Claro y oscuro, con tu color de acento', 'Aspecto'],
        ['Inglés y español', 'Aspecto'],
        ['Actualizaciones desde la propia app', 'Aspecto'],
      ],
    },
    dawn: {
      at: '07:00',
      title: 'Buenos días.',
      body: 'Biblion es gratis, para Windows 10 y 11 y para Linux (Ubuntu 24.04, Debian 13, Fedora 40 y posteriores).',
      download: 'Descargar Biblion',
      code: 'Ver el código',
      smartscreen: 'El instalador de Windows aún no está firmado: si Windows te avisa, elige Más información y luego Ejecutar de todas formas.',
    },
    footer: 'Hecho por Crystal. Biblion no está afiliado a los servicios a los que puede conectarse. Las portadas de las imágenes las dibuja Biblion para la demostración.',
    clockLabel: 'La hora de la noche, según bajas',
  },
}

function page(p) {
  const root = p.path ? '../' : ''
  const shot = (name) => `${root}screenshots/${name}`
  const hours = p.hours
    .map(
      (h, i) => `
    <section class="hour${i % 2 ? ' flip' : ''}" data-hour="${h.at}">
      <div class="words">
        <p class="at"><time>${h.at}</time></p>
        <h2>${text(h.title)}</h2>
        <p>${text(h.body)}</p>
      </div>
      <figure class="shot"><img src="${shot(h.img)}" alt="${esc(h.alt)}" width="1440" height="900" loading="lazy" decoding="async"></figure>
    </section>`,
    )
    .join('\n')
  const groups = [...new Set(p.contents.items.map(([, g]) => g))]
  const contents = groups
    .map(
      (g) => `
        <li class="group"><span>${esc(g)}</span>
          <ol>${p.contents.items
            .filter(([, x]) => x === g)
            .map(([item]) => `<li>${esc(item)}</li>`)
            .join('')}</ol>
        </li>`,
    )
    .join('')
  return `<!doctype html>
<html lang="${p.lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(p.title)}</title>
<meta name="description" content="${esc(p.description)}">
<link rel="canonical" href="${SITE}${p.path}">
<link rel="alternate" hreflang="${p.lang}" href="${SITE}${p.path}">
<link rel="alternate" hreflang="${p.other.lang}" href="${SITE}${p.other.path}">
<link rel="alternate" hreflang="x-default" href="${SITE}">
<link rel="icon" href="${root}assets/icon.svg" type="image/svg+xml">
<meta name="theme-color" content="#0f1320">
<meta property="og:type" content="website">
<meta property="og:title" content="${esc(p.title)}">
<meta property="og:description" content="${esc(p.description)}">
<meta property="og:url" content="${SITE}${p.path}">
<meta property="og:image" content="${SITE}screenshots/home.png">
<meta name="twitter:card" content="summary_large_image">
<link rel="preload" href="${root}assets/fonts/literata.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${root}assets/site.css">
</head>
<body>
<canvas id="night" aria-hidden="true"></canvas>
<a class="skip" href="#main">${p.lang === 'es' ? 'Ir al contenido' : 'Skip to content'}</a>
<header class="top">
  <a class="brand" href="${root}${p.path}"><img src="${root}assets/icon.svg" alt="" width="28" height="28">Biblion</a>
  <nav>
    <a href="${DOWNLOAD}">${esc(p.nav.download)}</a>
    <a href="${REPO}">${esc(p.nav.code)}</a>
    <a href="${root}${p.other.path}" hreflang="${p.other.lang}" lang="${p.other.lang}">${esc(p.other.name)}</a>
  </nav>
</header>
<p class="clock" aria-label="${esc(p.clockLabel)}"><time>21:30</time></p>
<main id="main">
  <section class="hero" data-hour="21:30">
    <div class="words">
      <h1>${text(p.hero.title)}</h1>
      <p class="lede">${text(p.hero.lede)}</p>
      <p class="actions"><a class="button lamp" href="${DOWNLOAD}">${esc(p.hero.download)}</a><a class="button" href="${REPO}">${esc(p.hero.code)}</a></p>
      <p class="note">${esc(p.hero.note)}</p>
    </div>
    <figure class="shot hero-shot"><img src="${shot('home.png')}" alt="${esc(p.hero.alt)}" width="1440" height="900" fetchpriority="high"></figure>
  </section>
  <section class="film">
    <h2>${text(p.film.title)}</h2>
    <video controls preload="none" playsinline width="1920" height="1080" poster="${root}video/poster-${p.lang}.jpg" aria-label="${esc(p.film.label)}">
      <source src="${root}video/biblion-${p.lang}.mp4" type="video/mp4">
    </video>
  </section>
${hours}
  <section class="hour privacy" data-hour="${p.privacy.at}">
    <div class="words">
      <p class="at"><time>${p.privacy.at}</time></p>
      <h2>${text(p.privacy.title)}</h2>
      <p>${text(p.privacy.body)}</p>
    </div>
    <ul class="promises">${p.privacy.points.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>
  </section>
  <section class="contents" data-hour="06:00">
    <h2>${esc(p.contents.title)}</h2>
    <ol class="toc">${contents}
    </ol>
  </section>
  <section class="dawn" data-hour="${p.dawn.at}">
    <p class="at"><time>${p.dawn.at}</time></p>
    <h2>${text(p.dawn.title)}</h2>
    <p>${text(p.dawn.body)}</p>
    <p class="actions"><a class="button lamp" href="${DOWNLOAD}">${esc(p.dawn.download)}</a><a class="button" href="${REPO}">${esc(p.dawn.code)}</a></p>
    <p class="note">${esc(p.dawn.smartscreen)}</p>
  </section>
</main>
<footer><p>${esc(p.footer)}</p></footer>
<script src="${root}assets/night.js"></script>
<script src="${root}assets/site.js"></script>
</body>
</html>
`
}

for (const p of Object.values(PAGES)) {
  const out = join(docs, p.path, 'index.html')
  mkdirSync(dirname(out), { recursive: true })
  writeFileSync(out, page(p))
  console.log('wrote', out)
}
