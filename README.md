<p align="center">
  <img src="apps/desktop/src-tauri/icons/128x128@2x.png" width="112" alt="Biblion">
</p>

<h1 align="center">Biblion</h1>

<p align="center">
  <b>Your library, on your computer.</b><br>
  A fast, private reader and library manager for your books, comics and audiobooks:<br>
  EPUB, MOBI, AZW3, PDF, CBZ/CBR, M4B, MP3 and more, all in one place.
</p>

<p align="center">
  <a href="https://github.com/3Vynia/Biblion/releases">Download</a> ·
  <a href="#features">Features</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="CHANGELOG.md">What's new</a> ·
  <a href="#build-from-source">Build from source</a>
</p>

![Home: continue reading, the books in progress and the latest additions](docs/screenshots/home.png)

## Features

### In your language

Biblion speaks English and Spanish. It starts in the language of your system,
and you can pick another in Settings, under Appearance.

### A library that stays fast

Point Biblion at your folders and it reads every book once: titles, authors,
series, covers. After that, opening it takes a moment, rescans skip what has
not changed, and folders are watched, so new downloads show up on their own.
Browse by author, series, subject, format or collection, filter by what you
are reading or have finished, and search everything at once, or just the
screen you are on.

![The cover grid with a book's details](docs/screenshots/library.png)

### Your files, in order

Pick as many books as you like and add them to a collection, mark them as
finished or change their author, series or subjects together. Copy books to a
USB drive, move them between folders or give their files tidy names: you see
every change before it happens, nothing is overwritten, and moves and new names
can be undone. Everything is also in the menu of the right button.

### Comfortable reading

- **EPUB, MOBI and AZW3** with day, sepia, night and console themes, your
  choice of font, size, spacing and margins, and one or two pages.
- **Highlights, notes and bookmarks** in books, PDF files and comics, where you
  can also mark an area of the page. All gathered in a Notes screen and
  exportable to Markdown.
- **Dictionaries** that work offline, between languages or from a language to
  itself. They find a word from its other forms: "dijeron" leads to *decir*.
  Download them with one click or add your own StarDict files.
- **Text documents** too: FB2, TXT, DOCX, ODT and RTF open as books, with their
  chapters, notes and pictures, and everything above works in them.
- **PDF** with zoom, contents, search and page colours: warm, ink or inverted.
- **Comics and manga** (CBZ, CBR, CB7, CBT): single pages, spreads,
  right-to-left, or a long strip.
- **DjVu**, for scanned books.
- **Gestures** for the touchpad and the mouse: turn pages, change the size of the
  text, go back and forward. Each can be tried, changed or turned off.

![Reading Frankenstein in the sepia theme](docs/screenshots/reader.png)

![Dictionaries to download, by language](docs/screenshots/dictionaries.png)

### Audiobooks

Choose the folder where you keep them in *Settings → Library*. An M4B file is
a book, and so is a folder of MP3 files. The player has chapters, speed, a
sleep timer and bookmarks, remembers where you were, and goes on in a small
bar while you browse your library. Music outside that folder is left alone.
See them as CDs, cassettes or classic covers.

![Listening to Frankenstein, shown as a CD](docs/screenshots/audiobook.png)

### Read aloud

Press the headphones in any book made of text and a natural voice reads it to
you, marks each sentence and turns the pages. Choose between three voice
models, with their clarity, speed and memory in sight, and then the voice, its
pace, the pauses and the style, such as a deep and slow one for tales of
mystery. The voice is made on your computer: it works offline, and
what you read is never sent anywhere.

### Free books, when you ask

Turn on **Project Gutenberg** (classic books) or **LibriVox** (classics read
aloud by volunteers). Each has its own screen, where you browse by subject and
language or search, and add what you like to your library with one click. Their rights are checked for the United States; elsewhere, check your
country's law.

Downloads can be paused, and go on from where they were if the connection is
cut or Biblion is closed.

### Manga, when you ask

Search manga, manhwa and comics on all the sources you choose at once, or open
one and use its own filters. Download a chapter, a few or a whole series: each
becomes a comic file in your manga folder, read like any other comic. Biblion
brings no sources: you add the lists of extensions you want, and the engine that
does the work, Suwayomi, starts and rests by itself on your computer.

Extensions are small programs made by other people, so add only lists you
trust. What you download from the sites they read is up to you and the law of
your country.

### Your own catalogs

Add the OPDS catalog of a server you use (Calibre-Web, Komga, Kavita,
Suwayomi…) or of any site that offers one. Browse its shelves, search it and
add its books to your library. Biblion brings no catalogs: you add them, with
their login, and only those servers are contacted. Plain http is only allowed
for a server on your own network.

### Book details, when you ask

Comics are named from their files ("Superman 012.cbr" is issue 12 of
*Superman*, "Magik v02.cbz" is volume 2 of *Magik*), and any book's details can
be edited by hand. If you turn it on, Biblion also looks them up:

- **Open Library**, for books,
- **AniList**, for manga, manhwa and light novels,
- **Grand Comics Database**, for comics, issue by issue.

You choose, field by field, what to take: cover, authors, description,
subjects, dates. A whole series can be filled in at once, and comics can carry
their details inside the file for other programs to read (a CBR becomes a CBZ,
and you choose whether the original stays).

![Searching Open Library and AniList for Dune](docs/screenshots/online-details.png)

### A reading ambience

Music written live while you read, played with recorded guitar, piano, harp and
cello: no piece is heard twice, and it answers your page turns. Choose a scene,
or mix in rain, birds, a night train or a purring cat and save it as yours. Add
your own music folder, which can take turns with the instruments, and let it
all fade out with a sleep timer. The instruments come inside Biblion: nothing
is downloaded.

The recordings are in the public domain (CC0):
[VCSL](https://github.com/sgossner/VCSL) (piano and harp), Karoryfer
([cello](https://github.com/sfzinstruments/karoryfer-bigcat.cello) and
[electric guitar](https://github.com/sfzinstruments/karoryfer.emilyguitar)) and
[FreePats](https://freepats.zenvoid.org/Guitar/acoustic-guitar.html) (Spanish
guitar).

![The ambience settings with the Rainy library scene playing](docs/screenshots/ambience.png)

### Reading statistics

See a week, a month or a year: time read, today and your streak, a calendar of
reading days, the books you finished and the ones you read most. Set goals for
books a year, minutes a day and pages a week, and correct the time of a book
left open by mistake.

![Reading statistics for the year](docs/screenshots/stats.png)

### And also

- **Library health**: duplicate files, books that could not be read, and
  missing files, with a safe way to tidy them up.
- **Backups**: one file with your progress, highlights, notes, collections,
  reading time and edited details, made daily on its own and restorable on
  another computer, even if your books moved.
- **Keyboard shortcuts** for everything: press <kbd>?</kbd> to see them.
- **Light and dark themes**, with a choice of accent colours.

## Privacy

Biblion works offline. It has no account and sends no usage data. Only these
things can reach the internet, and all stay off until you turn them on in
*Settings → Online services*:

- looking up a word on Wiktionary (only that word is sent);
- searching Open Library and AniList for a book you choose (only the title,
  author and ISBN you search for are sent);
- searching the Grand Comics Database for a comic (only the title is sent; its
  data is licensed [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/));
- downloading dictionaries from FreeDict, and those made from Wiktionary by
  [wiktionary_stardict](https://github.com/xxyzz/wiktionary_stardict), kept on
  GitHub and Hugging Face;
- downloading the voices that read aloud, once and only when you ask, from
  Hugging Face and GitHub:
  [Supertonic 3](https://huggingface.co/Supertone/supertonic-3) by Supertone
  (OpenRAIL-M, which does not allow using them to deceive, harm or pass for
  someone), [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M) by hexgrad with
  the pronunciations of [Misaki](https://github.com/hexgrad/misaki) (Apache 2.0),
  and [Pocket TTS](https://huggingface.co/kyutai/pocket-tts) by Kyutai
  (CC BY 4.0);
- searching and downloading from Project Gutenberg, which is also told the name
  and web page of Biblion, as its rules ask;
- searching and downloading LibriVox audiobooks, kept at archive.org;
- browsing and downloading from the OPDS catalogs you add, and only those;
- looking for a new version of Biblion on GitHub, when you press the button
  or turn on looking at each start, and downloading it when you choose to
  update (it is installed only if it carries Biblion's signature);
- downloading the manga engine, [Suwayomi](https://github.com/Suwayomi/Suwayomi-Server)
  (MPL 2.0) from GitHub with its Java, [Eclipse Temurin](https://adoptium.net)
  (GPL 2.0 with the Classpath exception), both checked before use. The engine
  runs on your computer, listening only there, only while you use it, and with
  a new password each time, so no other program can use it. It contacts the
  lists and sources you add.

Biblion is not affiliated with any of these services.

## Download

Installers for **Windows** (`.exe`) and **Linux** (`.AppImage`, `.deb`, `.rpm`)
are on the [releases page](https://github.com/3Vynia/Biblion/releases). On Linux
you need a system from 2024 on, such as Ubuntu 24.04, Debian 13 or Fedora 40.

Once installed, Biblion updates itself from *Settings → About*. Each release
also has `SHA256SUMS.txt`, to check that a download arrived whole.

> The Windows installer is not signed yet, so Windows may show a SmartScreen
> warning the first time: choose *More info → Run anyway*.

On Linux, the ambience sounds use GStreamer (`gst-plugins-base` and
`gst-plugins-good`, installed with the `.deb` and `.rpm` packages). M4B
audiobooks also need an AAC decoder, such as the one in `gst-libav`.

## Build from source

You need Rust, Node.js with pnpm, and the
[Tauri v2 system dependencies](https://v2.tauri.app/start/prerequisites/).

```bash
cd apps/desktop
pnpm install
pnpm tauri dev      # run in development
pnpm tauri build    # make the installers for this system
pnpm test           # unit tests
pnpm e2e            # end-to-end tests, against a mock backend (see dev/)
cargo test          # the Rust core and app
```

Set `BIBLION_DATA_DIR=/some/folder` to try Biblion with a separate library.
The screenshots above come from `SCREENSHOTS=1 pnpm exec playwright test e2e/screenshots.spec.ts`.

### Command line

The core also comes with a small command-line tool:

```bash
cargo build --release
B=./target/release/biblion
$B --data ~/biblion-data scan /path/to/books     # incremental
$B --data ~/biblion-data search "garcia marquez" # accent-insensitive
$B --data ~/biblion-data list --sort author --limit 50
$B --data ~/biblion-data apply-metadata details.json
```

## How it is built

A Rust core (`crates/biblion-core`) with SQLite and full-text search does the
heavy work: scanning, metadata, covers, search and statistics. The desktop app
(`apps/desktop`) is [Tauri 2](https://tauri.app) with a
[Svelte 5](https://svelte.dev) interface, and reads books with
[foliate-js](https://github.com/johnfactotum/foliate-js) and
[pdf.js](https://mozilla.github.io/pdf.js/). See
[ARCHITECTURE.md](ARCHITECTURE.md) for the details.

## License

© 2026 Crystal. Biblion is free software: you can use, study, share and change it under the terms of the [GNU General Public License](LICENSE), version 3 or (at your option) any later version. It comes with no warranty.
