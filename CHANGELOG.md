# Changelog

## 0.3.5 (31 December 2026)

Biblion is free software now, under the GNU GPL 3.0 or later.

### New

- **Effects in three levels.** *Settings → Appearance → Effects* chooses how much Biblion moves: *None*, everything still and lightest; *Subtle*, soft entrances and covers that lift; or *Full*, where covers turn a little towards you with light running over them, progress glows, and the big card at home has rising specks of light and a warm lamp that follows the pointer. If animations were off before, Biblion starts at *None*. The system's reduce motion setting is always respected.
- **A new home.** The big card is a night sky, says the series of the book, and beside it shows this week's reading day by day with your streak; it goes under the book on narrow windows. The rows of the home turn and shine like the library, and the date is under the greeting.
- **Continue reading in the menu.** The book you are reading sits on top of the menu, with its progress, and opens where you left it.
- **Picking books, made over.** Press *Select* and a bar takes the place of the title with the count and every action. Marks sit on the corner of each cover, a box dragged over the covers picks them, Space picks and Delete sends to the bin, always asking first. A new search starts over, so nothing hidden is touched.
- **Collections in the book panel.** Only the collections the book is in are shown, each with its ×; *Add to collection* opens a small list with search, ticks, counts and a way to make a new one. *To read* is a bookmark next to the heart.

### Changed

- The menu groups fold on their own and stay as you leave them, without branch lines.
- The search button left the menu: Ctrl+K opens the search.

### Fixed

- **Reading aloud on Linux.** The sentences already read stayed marked on the page; now only the one being read is.
- The last page finishes a book or volume in every mode: the last spread, a short last page in a strip, and the last screen.
- Audiobooks no longer overlap in the rows of the home.

## 0.3.4 (26 December 2026)

### New

- **Next chapter or volume in the reader.** At the end of a comic, manga or manhwa that is part of a series, also in PDF, the next one appears in a corner; turn the page once more, or press *Continue*, and it opens without leaving the reader. Turning back from the first page offers the one before. Books of text are read to their end without it; a PDF counts as drawn by its subjects (Manga, Manhwa, Comics…), its folder, or the other volumes of its series.
- **Who the author is.** An author's page can show their photo and a short biography from Wikipedia, with their years and where they were born. It is off until you turn it on, only the author's name is sent, and what is found stays on your computer. If Biblion picks the wrong person, *Not this author* hides it, and *Search again* brings it back. Mangaka that Wikipedia does not know are looked for on AniList.

- **Pictures up close.** A picture in a book opens on its own with a double click, or a click in the middle of the page, and zooms with the wheel or the buttons. In a PDF, a double click where the page has no text opens the whole page large.
- **Settings for one book.** *Only for this book*, in the reading settings, lets a book keep its own letters, spacing and colours while the others keep theirs.
- **Reading by itself.** The play button, or P, turns the pages every few seconds, or moves a book that scrolls slowly down, at the speed you choose. It stops at the end of the book.
- **Reading guide.** A band follows the line you read and the rest gets darker; it sits on whole lines and moves with the pointer or the up and down arrows. In the reading settings, under *Light*, and in a PDF's view settings. On a scanned page, which has no text, the band follows the pointer freely and the arrows move it one line's height.
- **What a new version brings.** When Biblion finds a new version, it shows what it brings next to *Update now*, and *Settings* in the menu stays marked until it is installed. After updating, a window says once what is new. Every version's changes are in *Settings → About*.

### Changed

- Settings, Downloads and the manga sources use the whole window, on large and small screens.
- No scroll bars: everything scrolls as before, without them.

### Fixed

- **Turning pages in a book.** Pages turned quickly could be lost while the next chapter loaded, and the number under the page counted letters, so it jumped by several or stayed put. Now each press is one screen, quick presses all count, and it says the page of the chapter you are on.

## 0.3.3 (24 December 2026)

### Fixed

- **Manga on Windows.** The manga engine stopped as soon as it started on Windows, because Biblion gave it its folder in a form Java does not read. Now it starts.
- If the manga engine stops while starting, Biblion says why, tries once more, and downloads it again by itself if its files are damaged.
- Details from the internet given to a whole series only filled in what each volume lacked, so an author taken wrongly from the file names stayed. Now what you tick goes to every volume; each keeps its own title and cover.

## 0.3.1 (22 December 2026)

This version lets Biblion update itself from now on, and makes it safer.

### New

- **Updates from inside Biblion.** *Settings → About* looks for a new version when you ask and installs it with one click, without downloading Biblion again: the AppImage and Windows replace themselves and open again, and the `.deb` and `.rpm` packages ask for your password to install. Each update must carry Biblion's signature, or it is not installed, and a backup is made first. To be told at each start, turn on *Look for new versions when Biblion opens*; it is off until you do. Copies of 0.3.0 and older need to install this version by hand once.

### Fixed

- Moving to the trash a book whose drive was unplugged took it out of Biblion with its notes and progress. Now it stays, and Biblion says to connect the drive.

### Privacy

- The passwords of your catalogs are kept in a settings file that only your user can read.
- The libraries Biblion is built with are up to date, with their security fixes, and every change is now tested on GitHub before it is released.
- The manga engine gets a new password each time it starts, so no other program on your computer can use it. Biblion also tells you what extensions are before you add a list of them.
- Biblion opens folders for you, never other files, so it cannot be used to start a program.

## 0.3.0 (18 December 2026)

This version brings manga, natural voices that read to you, and the tools to put your whole library in order.

### Library

- **A shorter menu.** Sections are gathered in Library, My reading and Discover, which unfold like the branches of a tree and open where you left them. Pin the ones you use most with the right button. Settings has fewer entries, and Library health is under Settings → Library.
- **Work with many books at once.** Pick them with the select button, <kbd>Ctrl</kbd>+click, <kbd>Shift</kbd>+click for a whole stretch or <kbd>Ctrl</kbd>+<kbd>A</kbd>. Then add them to a collection or to favourites, mark them as finished or not read, or send them to the trash.
- **Edit many books together**: author, series with its numbers in order, subjects, language and publisher. What you leave empty stays as it was.
- **Look after the files**: copy books to a folder or a USB drive, move them inside your library or give them tidy names. You see every change before it happens, nothing is overwritten, and moves and new names can be undone.
- **A menu on the right button** for books, collections and sections.
- **Each screen has its own search.** Books, each collection, series and format, authors, series, subjects and notes search only what they show (<kbd>Ctrl</kbd>+<kbd>F</kbd> or <kbd>/</kbd>); the whole library is <kbd>Ctrl</kbd>+<kbd>K</kbd>. Names are found by any part and without accents: *guin* finds *Le Guin*, *cortazar* finds *Cortázar*.
- The library search can stay hidden until you call it, in *Settings → Appearance*.
- **The Biblion folder.** The first time it opens, Biblion asks where to make its own folder, with `Books`, `Audiobooks`, `Manga` and `Data` inside, and moves its data there. Everything it downloads goes into it; your own library folders, anywhere, stay as they are unless you ask. Settings → Library → *Locations* shows every place with its full path, opens it, and changes it after showing the old and new path; what Biblion downloaded can move along (with reading progress and notes). An unplugged drive is noticed at start instead of starting an empty library.
- **One list of library folders.** Book and audiobook folders are one list now; each folder says what it holds (books, audiobooks or both), and Biblion's own folders are marked as such.

### Reading

- **Much more to set while reading.** Books of text now have a theme of your own colours, any font on your computer, weight, space between letters, words and paragraphs, indent, margins and the longest line as sliders, warmth and brightness for the evening, pages that slide or not, and what the bar under the page shows, clock included. In the reader they come in tabs; each slider can be put back alone.
- PDF files, comics and scanned books have contrast besides brightness.
- *Settings → Reading* has a tab for each kind of book, next to a page that shows what you change as you change it.
- **Touchpad and mouse gestures**: go back and forward with two fingers or the side buttons, and turn the pages of a book or pinch to change its size. *Settings → Touchpad & mouse* has a place to try them and lets you change or turn off each one.

### Read aloud

- **Read aloud.** Press the headphones while you read a book made of text (<kbd>L</kbd>) and a natural voice reads it to you, marks each sentence and turns the pages. The voice is made on your computer, so your books are never sent anywhere, and the voices are only downloaded when you ask.
- Three voice models to choose from, each with its clarity, speed and memory in sight: *Supertonic 3* (quick, 31 languages), *Kokoro* (Spanish and English) and *Pocket TTS* (Spanish, English, German, Italian and Portuguese). Each book is read by one that speaks its language.
- Choose the voice, its speed, the pause between paragraphs, and the language of each book. The *Mystery* style is deep and slow, with an echo, and goes well with the new ambience *Abandoned place*.
- Select some text and choose *Listen* to start there. The ambience gets quieter while the voice speaks.

### Discover

- **Manga.** A new *Manga* screen searches manga, manhwa and comics on every source you choose at once, starting with what is popular. Open a series to see its story and chapters, and download one, a few (Shift+click ticks a run) or all of them: each chapter becomes a comic file in your manga folder, one folder for each series, and is read in the library like any comic. You add a list of extensions by its address and pick sources by language; those for adults stay hidden unless a switch in Settings shows them. Turning it on downloads the engine that does the work (Suwayomi, with its own Java) once; after that it starts when needed and rests by itself, on your computer only. Off until you turn it on.
- **Each manga source on its own.** Open a source to see what is popular or new there, search it, and use its own filters: genres to ask for or leave out, kinds, order, status. The search across sources can keep to the languages you pick.
- **Free books and free audiobooks**, each in its own screen. Once turned on, they open with the most popular and can be filtered by subject and language, and sorted.
- **Catalogs.** Add the OPDS catalog of a server you use, such as Calibre-Web, Komga, Kavita or Suwayomi, with its login if it asks. Browse its shelves, search it and add its books to your library; they go to *Downloads* like the rest. Biblion brings no catalogs, and they stay off until you turn them on.
- **Downloads.** Free books, audiobooks, dictionaries and voices now share one screen, where you can pause them, go on or cancel. If the connection is cut, they go on by themselves; if Biblion is closed, they go on when you open it. Nothing starts again from zero, unless the site does not allow it.
- **A folder for each download service.** Before the first download from Project Gutenberg, LibriVox or a catalog, Biblion asks where it should go and suggests a folder (where earlier downloads already are). Inside, it names everything for you, by author and title. *Settings → Library* shows and changes them; what was downloaded before stays where it is.

### Ambience

- **A new ambience.** Recorded guitar, piano, harp, cello and a soft electric guitar now play pieces that Biblion writes as it goes, each with its own key, chords and tune. Choose who plays, how lively and how big the room is, or ask for another piece.
- The ambience has a new panel: scenes with their own light, sounds as tiles that fill with their volume, and *Surprise me*, which makes a mix at random.
- New sounds: birds, stream, wind chimes, purring cat, night train, old record and green noise. They come and go a little, as outside. New scenes: *Forest path*, *Night train*, *Sofa and cat* and *Quiet temple*.
- Your own music is now read by Biblion itself, so MP3, M4A, FLAC, OGG and WAV play without installing anything. Songs mix into each other, you can move along them, and they can take turns with the instruments.

### Stats

- **Reading stats, redone.** See a week, a month or a year. Today has its own ring and streak, the month is a calendar you can read, and the year shows twelve small months that open with a click.
- **More goals**: minutes a day and pages a week, besides books a year.
- **Correct reading time**: a book left open all night, or time counted twice, can be changed or removed day by day. Biblion asks before saving.

### And also

- Audiobooks: choose how far back and forward the buttons and arrows go.
- *Settings → About* shows what is new in each version, how Biblion is made and how to help.
- *Settings → Online services* has a switch for downloading voices, off until you turn it on, and a list of everything that was downloaded, to remove what you do not want.
- Narrow windows: the sidebar keeps to its icons, and Settings, Catalogs and the audiobook player rearrange to fit.

### Fixed

- Big downloads no longer fail after half an hour on slow connections.
- The disc and the cassette of an audiobook slow down and stop where they are, and start again from there, instead of jumping back and shrinking.

### Good to know

- On Linux it now needs a system from 2024 on, such as Ubuntu 24.04, Debian 13 or Fedora 40. Older ones can stay on 0.2.1.
- Tested on Linux. The Windows installer is built automatically and has not been tried by hand yet.
- Every touchpad is different: if the gestures feel too quick or too slow, change them in *Settings → Touchpad & mouse*.
- On Linux, M4B audiobooks need an AAC decoder. The `.deb` and `.rpm` packages recommend one; the AppImage does not include it, so it may play MP3 but not M4B.

## 0.2.1 (13 December 2026)

### New

- **Reader settings for each kind of book.** PDF files, comics and scanned books (DjVu) now have their own, apart from those of text: background, brightness, fit, width of the strip and space between pages. You will find them in the reader and in *Settings → Reading*.
- **Highlights, notes and bookmarks in PDF files, comics and scanned books.** Select text in a PDF file to highlight it, or drag over any page to mark an area, with a colour and a note. Bookmarks keep the exact place on long pages. Everything is in *Notes* with the rest of your library.
- **Page colour.** The background no longer changes the pages of a PDF file. Their colour is now a choice of its own, also for comics and scanned books: original, white, warm, ink or inverted.
- **Pages of the same width.** The pages of a PDF file are all shown equally wide, whatever the size of each one, and without a gap they read as a single long page.

### Fixed

- Pages of comics and DjVu books did not load: every page said that it could not be read. The files were never damaged.
- Long PDF files and comics took gigabytes of memory, until the system closed Biblion. Now only what is near the screen is drawn, at the same quality, and memory is given back as you read.
- Pressing an arrow twice quickly in a PDF file moved only one page.

## 0.2.0 (13 December 2026)

This version is about comics, dictionaries and languages: comics get real details, words are explained in their own language, and Biblion now speaks Spanish.

### New

- **Spanish interface.** Biblion starts in the language of your system, and you can change it in *Settings → Appearance*.
- **More formats**: FB2, TXT, DOCX, ODT, RTF, DjVu, CB7 and CBT.
- **Details for comics**, from the Grand Comics Database: authors, date, publisher and genre of each issue. Manga volumes are found by the name of their work.
- **A whole series at once**: fill in what each book lacks with one search.
- **Details inside your comics**, for other programs to read. CBZ files are updated in place; a CBR becomes a CBZ with the same pages, and you choose whether the original is deleted.
- **Dictionaries to download**, from Wiktionary and FreeDict. Many explain a language in itself, and they find a word from its other forms: "dijeron" leads to *decir*, "went" to *go*.
- **Free books and audiobooks** from Project Gutenberg and LibriVox.
- **Audiobooks look the part**: as a CD, a cassette or a classic cover. They now have a place of their own, apart from books.

### Better

- Settings are reorganised, with a search of their own and a new look.
- Files with several chapters, such as "Series - 01-10.pdf", are recognised as a series.
- If a source does not know who made an issue, Biblion suggests the authors of the issues around it, when they agree.

### Fixed

- Opening a book with a double click did not work in narrow windows.
- A comic page that failed to load once stayed blank until the comic was closed. Now it is asked for again, and there is a button to try by hand.
- After choosing a result in *Find details online*, Escape acted on the library behind the window.

### Privacy

Everything that uses the internet is still off until you turn it on in *Settings → Privacy & online*, and it only sends what you search for. No account, no usage data.

### Good to know

- Your library is updated the first time you open this version. Your files are not changed.
- The Grand Comics Database answers 30 searches an hour, so a long series is filled in over several goes.
- This version has been tested on Linux. The Windows installer is built automatically and has not been tried by hand yet: if something fails, please [open an issue](https://github.com/3Vynia/Biblion/issues).
- On Linux, M4B audiobooks need an AAC decoder. The `.deb` and `.rpm` packages recommend one; the AppImage does not include it, so it may play MP3 but not M4B.

## 0.1.1 (13 December 2026)

Biblion can now play your audiobooks, and two problems of the first release are fixed.

### New

- **Audiobooks**: choose their folder in *Settings → Library*. An M4B file is a book, and so is a folder of MP3 files. The player has chapters, speed, a sleep timer and bookmarks, remembers where you were, and goes on in a small bar while you browse.
- **Search forgives typos**: it suggests the right word, or uses it when nothing else is found.
- **Licences** of everything Biblion is built with, in *Settings → About*.

### Fixed

- Your own music did not play in the ambience on Linux.
- Looking words up on Wiktionary was on from the start. Now it is off until you turn it on, also if you are updating: you will find it in *Settings → Privacy & online*.

### Good to know

- On Linux, M4B audiobooks need an AAC decoder. The `.deb` and `.rpm` packages recommend one; the AppImage does not include it, so it plays MP3 but not M4B.
- Audiobooks have been tested on Linux, but not yet on Windows.

## 0.1.0 (14 November 2026)

The first release.
