//! Public facade. It is all the Tauri app needs: each method maps 1:1 to a
//! `#[tauri::command]`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use rusqlite::Connection;

use crate::covers::CoverCache;
use crate::dictionary::{self, Definition, Dictionary, DictionaryInfo};
use crate::health::{self, DuplicateGroup, DuplicateKind, HashCache, HealthBook, HealthCounts, ProblemKind};
use crate::scanner::{self, ScanEvent, ScanOptions, ScanReport};
use crate::spelling::{Correction, Speller};
use crate::stats::{self, ReadingStats};
use crate::{
    AudioBook,
    db, formats, Annotation, AnnotationEntry, AnnotationQuery, AuthorEntry, NewAnnotation, Book, BookId, BookStats, BookQuery, BookSummary, Error, Format, LibraryStats, Metadata, Page, Result,
    Shelf, TagEntry,
};

const MAX_IDLE_READERS: usize = 4;

pub struct Library {
    db_path: PathBuf,
    /// Write connection used by the scanner, which holds it for a whole scan.
    writer: Mutex<Connection>,
    /// Write connection for small user changes (progress, favourites…).
    /// SQLite still runs one write transaction at a time, but the scanner
    /// commits every few hundred books, so these wait milliseconds instead of
    /// the whole scan.
    user_writer: Mutex<Connection>,
    /// Reusable read connections (WAL allows reads while scanning).
    readers: Mutex<Vec<Connection>>,
    covers: CoverCache,
    scanning: AtomicBool,
    cancel: AtomicBool,
    /// Offline dictionaries, loaded on the first lookup.
    dictionaries: Mutex<Option<std::sync::Arc<Vec<Dictionary>>>>,
    /// Full-content hashes for duplicate checks, by (path, size, mtime).
    hashes: HashCache,
    /// Words of the library, for misspelled searches. Built when a search
    /// first needs it and dropped when titles or authors change.
    speller: Mutex<Option<std::sync::Arc<Speller>>>,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct EmbedPlan {
    /// Files written in place.
    pub write: usize,
    /// CBZ copies made, and about how much room they take.
    pub copy: usize,
    pub copy_bytes: u64,
    pub skipped: usize,
}

impl Library {
    /// Opens (or creates) a library in `data_dir`:
    /// `library.db` + `covers/thumbs/…`.
    pub fn open(data_dir: impl AsRef<Path>) -> Result<Self> {
        let data_dir = data_dir.as_ref();
        std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
        let db_path = data_dir.join("library.db");
        let mut writer = db::open(&db_path)?;
        // The scanner writes a lot at once: it gets a bigger cache.
        writer.execute_batch("PRAGMA cache_size = -65536;")?;
        db::migrate(&mut writer)?;
        let user_writer = db::open(&db_path)?;
        Ok(Self {
            covers: CoverCache::new(data_dir.join("covers"))?,
            db_path,
            writer: Mutex::new(writer),
            user_writer: Mutex::new(user_writer),
            readers: Mutex::new(Vec::new()),
            scanning: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            dictionaries: Mutex::new(None),
            hashes: HashCache::default(),
            speller: Mutex::new(None),
        })
    }

    fn read<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self.readers.lock().unwrap().pop();
        let conn = match conn {
            Some(c) => c,
            None => {
                let c = db::open(&self.db_path)?;
                c.execute_batch("PRAGMA query_only = ON;")?;
                c
            }
        };
        let out = f(&conn);
        let mut pool = self.readers.lock().unwrap();
        if pool.len() < MAX_IDLE_READERS {
            pool.push(conn);
        }
        out
    }

    fn write<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut conn = self.writer.lock().unwrap();
        f(&mut conn)
    }

    /// Writes made by the user; never blocked for the duration of a scan.
    fn user_write<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut conn = self.user_writer.lock().unwrap();
        f(&mut conn)
    }

    // ── Scanning ───────────────────────────────────────────────────────────

    /// Scans (blocking; in Tauri call it from `spawn_blocking`).
    /// Reads keep working meanwhile.
    pub fn scan(&self, opts: &ScanOptions, on_event: &(dyn Fn(ScanEvent) + Sync)) -> Result<ScanReport> {
        if self.scanning.swap(true, Ordering::SeqCst) {
            return Err(Error::corrupt("scanner", "a scan is already running"));
        }
        self.cancel.store(false, Ordering::SeqCst);
        let result = self.write(|conn| scanner::scan(conn, &self.covers, opts, &self.cancel, on_event));
        self.scanning.store(false, Ordering::SeqCst);
        if !matches!(&result, Ok(r) if r.added + r.updated + r.missing == 0) {
            self.forget_words();
        }
        result
    }

    pub fn cancel_scan(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::SeqCst)
    }

    // ── Queries ─────────────────────────────────────────────────────────

    pub fn list_books(&self, q: &BookQuery) -> Result<Page<BookSummary>> {
        self.read(|c| db::list_books(c, q))
    }

    /// For a search that found little: the same words as the library spells
    /// them, when that finds books. None when the spelling looks right.
    pub fn correct_search(&self, text: &str) -> Result<Option<Correction>> {
        let speller = {
            let mut cached = self.speller.lock().unwrap();
            match &*cached {
                Some(s) => s.clone(),
                None => cached.insert(std::sync::Arc::new(self.read(Speller::load)?)).clone(),
            }
        };
        let Some(text) = speller.correct(text) else { return Ok(None) };
        let total = self.list_books(&BookQuery { text: Some(text.clone()), limit: 1, ..Default::default() })?.total;
        Ok((total > 0).then_some(Correction { text, total }))
    }

    fn forget_words(&self) {
        *self.speller.lock().unwrap() = None;
    }

    /// The book at a path, if the library has it.
    pub fn book_at(&self, path: &Path) -> Result<Option<BookId>> {
        use rusqlite::OptionalExtension;
        let path = path.to_string_lossy();
        self.read(|c| Ok(c.query_row("SELECT id FROM books WHERE path = ?1", [path.as_ref()], |r| r.get(0)).optional()?))
    }

    pub fn get_book(&self, id: BookId) -> Result<Book> {
        self.read(|c| db::get_book(c, id))
    }

    pub fn list_authors(&self, prefix: Option<&str>, offset: u32, limit: u32) -> Result<Page<AuthorEntry>> {
        self.read(|c| db::list_authors(c, prefix, offset, limit))
    }

    pub fn list_series(&self, text: Option<&str>, offset: u32, limit: u32) -> Result<Page<(String, u64)>> {
        self.read(|c| db::list_series(c, text, offset, limit))
    }

    pub fn stats(&self) -> Result<LibraryStats> {
        self.read(db::stats)
    }

    // ── Backup ───────────────────────────────────────────────────────

    /// Progress, notes, collections, marks and reading time, ready to save.
    pub fn export_backup(&self) -> Result<crate::backup::LibraryBackup> {
        use base64::Engine;
        let (mut backup, edited) = self.read(crate::backup::export)?;
        // Covers the user chose live only as thumbnails: keep those too.
        for (e, id) in backup.edits.iter_mut().zip(edited) {
            let book = self.get_book(id)?;
            let Some(key) = book.cover_key.filter(|k| k.starts_with(&format!("{}-", book.fingerprint))) else { continue };
            if let Ok(bytes) = std::fs::read(self.covers.thumb_path(&key)) {
                e.cover = Some(base64::engine::general_purpose::STANDARD.encode(bytes));
            }
        }
        Ok(backup)
    }

    /// Merges a backup in (see `backup::restore`); `dry_run` only reports.
    pub fn restore_backup(&self, backup: &crate::backup::LibraryBackup, dry_run: bool) -> Result<crate::backup::RestoreReport> {
        use base64::Engine;
        let (report, covers) = self.user_write(|c| crate::backup::restore(c, backup, dry_run))?;
        if !dry_run {
            self.forget_words();
        }
        // A preview only reports: no cover is written.
        for (id, i) in covers.into_iter().filter(|_| !dry_run) {
            let Some(cover) = backup.edits.get(i).and_then(|e| e.cover.as_deref()) else { continue };
            match base64::engine::general_purpose::STANDARD.decode(cover) {
                Ok(bytes) => {
                    if let Err(err) = self.replace_cover(id, &bytes) {
                        tracing::warn!("could not restore the cover of book {id}: {err}");
                    }
                }
                Err(err) => tracing::warn!("a backed-up cover is not valid base64: {err}"),
            }
        }
        Ok(report)
    }

    // ── Library health ───────────────────────────────────────────────

    /// Duplicate books. Identical files are confirmed by hashing them whole,
    /// so the first call can take a moment on a large library.
    pub fn duplicates(&self, kind: DuplicateKind) -> Result<Vec<DuplicateGroup>> {
        self.read(|c| health::duplicates(c, kind, &self.hashes))
    }

    pub fn health_counts(&self) -> Result<HealthCounts> {
        self.read(health::counts)
    }

    /// Books whose file could not be read, or is gone.
    pub fn problem_books(&self, kind: ProblemKind, offset: u32, limit: u32) -> Result<Page<HealthBook>> {
        self.read(|c| health::problems(c, kind, offset, limit))
    }

    pub fn problem_ids(&self, kind: ProblemKind) -> Result<Vec<BookId>> {
        self.read(|c| health::problem_ids(c, kind))
    }

    /// Removes books from the library (records, progress, notes). Their files
    /// are left alone.
    pub fn remove_books(&self, ids: &[BookId]) -> Result<usize> {
        let removed = self.user_write(|c| health::remove(c, ids))?;
        self.forget_words();
        Ok(removed)
    }

    // ── Reading and user state ──────────────────────────────────────

    pub fn set_progress(&self, id: BookId, locator: &str, percent: f64, finished: bool) -> Result<()> {
        self.user_write(|c| db::set_progress(c, id, locator, percent, finished))
    }

    /// Adds reading time and page turns to a book's (local) day.
    pub fn log_reading(&self, id: BookId, day: &str, seconds: u32, pages: u32) -> Result<()> {
        self.user_write(|c| stats::log(c, id, day, seconds, pages))
    }

    /// Reading statistics for the days `from..=to` (`YYYY-MM-DD`) and the
    /// books finished between two unix times.
    pub fn reading_stats(&self, from: &str, to: &str, finished_from: i64, finished_to: i64) -> Result<ReadingStats> {
        self.read(|c| stats::stats(c, from, to, finished_from, finished_to, 8))
    }

    /// What was read in the days `from..=to`, book by book and day by day.
    pub fn reading_entries(&self, from: &str, to: &str) -> Result<Vec<stats::ReadingEntry>> {
        self.read(|c| stats::entries(c, from, to))
    }

    /// Corrects one book's day; zero time and pages removes it.
    pub fn set_reading(&self, id: BookId, day: &str, seconds: u32, pages: u32) -> Result<()> {
        self.user_write(|c| stats::set(c, id, day, seconds, pages))
    }

    pub fn set_favorite(&self, id: BookId, favorite: bool) -> Result<()> {
        self.user_write(|c| db::set_favorite(c, id, favorite))
    }

    pub fn set_rating(&self, id: BookId, rating: Option<u8>) -> Result<()> {
        self.user_write(|c| db::set_rating(c, id, rating))
    }

    pub fn update_metadata(&self, id: BookId, m: Metadata) -> Result<()> {
        let mut m = m;
        formats::util::normalize_metadata(&mut m);
        self.user_write(|c| db::update_metadata(c, id, &m))?;
        self.forget_words();
        Ok(())
    }

    /// What writing the details of these books inside their files would do.
    pub fn embed_plan(&self, ids: &[BookId]) -> Result<EmbedPlan> {
        let mut plan = EmbedPlan::default();
        for &id in ids {
            let book = self.get_book(id)?;
            match self.embed_target(&book) {
                Some(t) if t.copied => {
                    plan.copy += 1;
                    plan.copy_bytes += book.size;
                }
                Some(_) => plan.write += 1,
                None => plan.skipped += 1,
            }
        }
        Ok(plan)
    }

    /// Where a book's details would go; nothing for what is not a comic, is
    /// not on the disk, or has its CBZ copy already.
    fn embed_target(&self, book: &Book) -> Option<formats::comic_write::Embedded> {
        let comic = matches!(book.format, Format::Cbz | Format::Cbr | Format::Cb7 | Format::Cbt);
        if !comic || book.missing {
            return None;
        }
        formats::comic_write::target(Path::new(&book.path)).ok().filter(|t| !t.copied || !t.path.exists())
    }

    /// Writes a comic's details inside its file, or in a CBZ copy when the
    /// format cannot be written. Nothing when there was nothing to do.
    ///
    /// With `replace` the copy takes the original's place: the book becomes
    /// the CBZ, with its progress, notes and collections, and only then is
    /// the original deleted. The copy was checked whole by then.
    pub fn embed_details(&self, id: BookId, replace: bool, cancel: &AtomicBool) -> Result<Option<formats::comic_write::Embedded>> {
        let book = self.get_book(id)?;
        if self.embed_target(&book).is_none() {
            return Ok(None);
        }
        let original = Path::new(&book.path);
        let done = formats::comic_write::embed(original, &book.metadata, cancel)?;
        if done.copied && replace {
            let io = |e| Error::io(&done.path, e);
            let meta = std::fs::metadata(&done.path).map_err(io)?;
            let print = scanner::fingerprint(&done.path, meta.len()).map_err(io)?;
            self.user_write(|c| db::change_file(c, id, &done.path, Format::Cbz, meta.len(), scanner::mtime(&meta), &print))?;
            std::fs::remove_file(original).map_err(|e| Error::io(original, e))?;
        }
        Ok(Some(done))
    }

    pub fn create_shelf(&self, name: &str) -> Result<i64> {
        self.user_write(|c| db::create_shelf(c, name))
    }

    pub fn rename_shelf(&self, shelf: i64, name: &str) -> Result<()> {
        self.user_write(|c| db::rename_shelf(c, shelf, name))
    }

    /// Deletes a collection. The books in it are not touched.
    pub fn delete_shelf(&self, shelf: i64) -> Result<()> {
        self.user_write(|c| db::delete_shelf(c, shelf))
    }

    pub fn list_tags(&self, prefix: Option<&str>, offset: u32, limit: u32) -> Result<Page<TagEntry>> {
        self.read(|c| db::list_tags(c, prefix, offset, limit))
    }

    pub fn list_languages(&self) -> Result<Vec<(String, u64)>> {
        self.read(db::list_languages)
    }

    pub fn add_to_shelf(&self, shelf: i64, book: BookId) -> Result<()> {
        self.user_write(|c| db::add_to_shelf(c, shelf, book))
    }

    pub fn remove_from_shelf(&self, shelf: i64, book: BookId) -> Result<()> {
        self.user_write(|c| db::remove_from_shelf(c, shelf, book))
    }

    /// Ids of the shelves (collections) a book belongs to.
    pub fn book_shelves(&self, id: BookId) -> Result<Vec<i64>> {
        self.read(|c| db::book_shelves(c, id))
    }

    /// Changes the same details in many books. Returns how many changed.
    pub fn edit_many(&self, ids: &[BookId], edit: &crate::BulkEdit) -> Result<usize> {
        let changed = self.user_write(|c| db::edit_many(c, ids, edit))?;
        self.forget_words();
        Ok(changed)
    }

    /// The book's file was moved or renamed by Biblion itself.
    pub fn moved(&self, id: BookId, path: &Path) -> Result<()> {
        let mtime = std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| scanner::mtime(&m));
        self.user_write(|c| db::set_path(c, id, path, mtime))
    }

    pub fn add_many_to_shelf(&self, shelf: i64, books: &[BookId]) -> Result<usize> {
        self.user_write(|c| db::add_many_to_shelf(c, shelf, books))
    }

    pub fn set_many_favorite(&self, books: &[BookId], favorite: bool) -> Result<usize> {
        self.user_write(|c| db::set_many_favorite(c, books, favorite))
    }

    /// Marks books as finished, or as not read (their position is forgotten).
    pub fn set_many_finished(&self, books: &[BookId], finished: bool) -> Result<usize> {
        self.user_write(|c| db::set_many_finished(c, books, finished))
    }

    /// Takes several books out of a collection (they stay in the library).
    pub fn remove_many_from_shelf(&self, shelf: i64, books: &[BookId]) -> Result<usize> {
        self.user_write(|c| db::remove_many_from_shelf(c, shelf, books))
    }

    pub fn list_shelves(&self) -> Result<Vec<Shelf>> {
        self.read(db::list_shelves)
    }

    // ── Covers ──────────────────────────────────────────────────────────

    /// On-disk thumbnail path (the UI serves it via Tauri's asset protocol).
    pub fn thumbnail_path(&self, cover_key: &str) -> PathBuf {
        self.covers.thumb_path(cover_key)
    }

    pub fn covers_dir(&self) -> &Path {
        self.covers.root()
    }

    /// Full-resolution cover, extracted from the file on demand.
    pub fn full_cover(&self, id: BookId) -> Result<Option<Vec<u8>>> {
        let book = self.get_book(id)?;
        let path = Path::new(&book.path);
        if book.format.is_comic() {
            return Ok(formats::comic::read_page(path, 0).ok());
        }
        Ok(formats::extract(path, book.format)?.cover)
    }

    /// Sets the cover from image bytes (e.g. the first page of a PDF rendered
    /// by pdf.js in the UI, or an image chosen by the user).
    pub fn set_cover(&self, id: BookId, image_bytes: &[u8]) -> Result<String> {
        let book = self.get_book(id)?;
        let key = book.fingerprint.clone();
        self.covers.store(&key, image_bytes)?;
        self.user_write(|c| db::set_cover_key(c, id, &key))?;
        Ok(key)
    }

    /// Replaces a book's cover with one the user picked (e.g. from Open
    /// Library). It gets its own key, so views showing the old thumbnail
    /// refresh, and rescans keep it. Returns the new key.
    pub fn replace_cover(&self, id: BookId, image_bytes: &[u8]) -> Result<String> {
        let book = self.get_book(id)?;
        let hash = blake3::hash(image_bytes).to_hex();
        let key = format!("{}-{}", book.fingerprint, &hash[..10]);
        self.covers.store(&key, image_bytes)?;
        if let Some(old) = self.user_write(|c| db::set_user_cover_key(c, id, &key))? {
            self.covers.remove(&old);
        }
        Ok(key)
    }

    /// Books of a format without a cover (so the UI can render PDF covers in the background).
    pub fn books_without_cover(&self, format: Format, limit: u32) -> Result<Vec<BookId>> {
        self.read(|c| {
            let mut stmt = c.prepare_cached(
                "SELECT id FROM books WHERE cover_key IS NULL AND missing = 0 AND format = ?1 ORDER BY id LIMIT ?2",
            )?;
            let v = stmt.query_map(rusqlite::params![format.as_str(), limit], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            Ok(v)
        })
    }

    // ── Highlights, notes and bookmarks ────────────────────────────────────

    pub fn add_annotation(&self, a: &NewAnnotation) -> Result<i64> {
        self.user_write(|c| db::add_annotation(c, a))
    }

    /// `note`: `Some("")` removes it, `None` keeps it. `color`: `None` keeps it.
    pub fn update_annotation(&self, id: i64, note: Option<&str>, color: Option<&str>) -> Result<()> {
        self.user_write(|c| db::update_annotation(c, id, note, color))
    }

    pub fn delete_annotation(&self, id: i64) -> Result<()> {
        self.user_write(|c| db::delete_annotation(c, id))
    }

    pub fn book_annotations(&self, book: BookId) -> Result<Vec<Annotation>> {
        self.read(|c| db::book_annotations(c, book))
    }

    pub fn list_annotations(&self, q: &AnnotationQuery) -> Result<Page<AnnotationEntry>> {
        self.read(|c| db::list_annotations(c, q))
    }

    /// (highlights, bookmarks) in the whole library.
    pub fn annotation_counts(&self) -> Result<(u64, u64)> {
        self.read(db::annotation_counts)
    }

    // ── Dictionaries ─────────────────────────────────────────────────────

    /// Folder with the installed StarDict dictionaries.
    pub fn dictionaries_dir(&self) -> PathBuf {
        self.db_path.parent().map(|p| p.join("dictionaries")).unwrap_or_else(|| PathBuf::from("dictionaries"))
    }

    fn dictionaries(&self) -> std::sync::Arc<Vec<Dictionary>> {
        let mut slot = self.dictionaries.lock().unwrap();
        slot.get_or_insert_with(|| std::sync::Arc::new(dictionary::open_all(&self.dictionaries_dir()))).clone()
    }

    pub fn list_dictionaries(&self) -> Vec<DictionaryInfo> {
        self.dictionaries().iter().map(|d| d.info.clone()).collect()
    }

    /// Definitions of `word` in every installed dictionary.
    pub fn define(&self, word: &str) -> Vec<Definition> {
        self.dictionaries().iter().flat_map(|d| d.lookup(word)).collect()
    }

    /// Installs a dictionary from an `.ifo`, `.zip` or `.tar.gz` file.
    pub fn install_dictionary(&self, source: &Path) -> Result<Vec<DictionaryInfo>> {
        let dir = self.dictionaries_dir();
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        dictionary::install(&dir, source)?;
        *self.dictionaries.lock().unwrap() = None;
        Ok(self.list_dictionaries())
    }

    pub fn remove_dictionary(&self, id: &str) -> Result<Vec<DictionaryInfo>> {
        dictionary::remove(&self.dictionaries_dir(), id)?;
        *self.dictionaries.lock().unwrap() = None;
        Ok(self.list_dictionaries())
    }

    // ── Analysis ──────────────────────────────────────────────────────────

    /// Stats computed earlier for the book's current file, if any.
    pub fn book_stats(&self, id: BookId) -> Result<Option<BookStats>> {
        self.read(|c| db::get_stats(c, id))
    }

    /// Counts words, characters, chapters and images (EPUB) or pages (comics).
    /// Results are cached until the file changes. Reads the whole book, so
    /// call it on demand, not for every book during a scan.
    pub fn analyze(&self, id: BookId) -> Result<BookStats> {
        if let Some(s) = self.book_stats(id)? {
            return Ok(s);
        }
        let book = self.get_book(id)?;
        let path = PathBuf::from(&book.path);
        let format = book.format;
        let stats = std::panic::catch_unwind(move || match format {
            Format::Epub => formats::epub::analyze(&path),
            f if f.is_comic() => {
                formats::comic::list_pages(&path).map(|p| BookStats::new(0, 0, 0, p.len() as u32))
            }
            Format::Fb2 => formats::fb2::analyze(&path),
            f if f.is_document() => Ok(formats::document(&path, f)?.stats()),
            Format::Audio => formats::audio::describe(&path).map(|a| BookStats {
                words: 0,
                characters: 0,
                chapters: a.chapters.len() as u32,
                images: 0,
                // For an audiobook, the time it takes to hear it.
                reading_minutes: (a.seconds / 60.0).ceil() as u32,
            }),
            _ => Err(Error::UnsupportedFormat(format!("content analysis is not available for {}", format.as_str()))),
        })
        .map_err(|_| Error::corrupt("analysis", "panic while reading the file"))??;
        self.user_write(|c| db::put_stats(c, id, &book.fingerprint, &stats))?;
        Ok(stats)
    }

    // ── Audiobooks ────────────────────────────────────────────────────────

    pub fn audio_book(&self, id: BookId) -> Result<AudioBook> {
        formats::audio::describe(Path::new(&self.audio_path(id)?))
    }

    /// The files of an audiobook, in listening order.
    pub fn audio_files(&self, id: BookId) -> Result<Vec<PathBuf>> {
        formats::audio::files(Path::new(&self.audio_path(id)?))
    }

    fn audio_path(&self, id: BookId) -> Result<String> {
        let book = self.get_book(id)?;
        if book.format != Format::Audio {
            return Err(Error::UnsupportedFormat(format!("{} is not an audiobook", book.format.as_str())));
        }
        Ok(book.path)
    }

    // ── Comics ────────────────────────────────────────────────────────────

    pub fn comic_pages(&self, id: BookId) -> Result<Vec<String>> {
        let book = self.get_book(id)?;
        if book.format == Format::Djvu {
            let pages = formats::djvu::page_count(Path::new(&book.path))?;
            return Ok((1..=pages).map(|n| n.to_string()).collect());
        }
        formats::comic::list_pages(Path::new(&book.path))
    }

    pub fn comic_page(&self, id: BookId, index: usize) -> Result<Vec<u8>> {
        let book = self.get_book(id)?;
        if book.format == Format::Djvu {
            return formats::djvu::read_page(Path::new(&book.path), index);
        }
        formats::comic::read_page(Path::new(&book.path), index)
    }

    /// What the reader is given when it cannot open the file as it is: a text
    /// document as EPUB, or a FictionBook out of its zip.
    pub fn converted(&self, book: &Book) -> Result<Option<Vec<u8>>> {
        let (path, format) = (PathBuf::from(&book.path), book.format);
        if format == Format::Fb2 {
            return formats::fb2::read(&path).map(Some);
        }
        if !format.is_document() {
            return Ok(None);
        }
        let mut meta = book.metadata.clone();
        std::panic::catch_unwind(move || {
            let mut doc = formats::document(&path, format)?;
            // The language matters for hyphenation and the title for nothing
            // else: take what the library knows.
            std::mem::swap(&mut doc.metadata, &mut meta);
            doc.to_epub().map(Some)
        })
        .map_err(|_| Error::corrupt("document", "panic while reading the file"))?
    }
}
