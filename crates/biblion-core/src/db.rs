//! SQLite schema, migrations and queries.
//!
//! Design choices for 200k+ books:
//! - WAL + `synchronous=NORMAL`: concurrent reads while scanning.
//! - Authors/tags are normalised (for browsing) **and** denormalised into
//!   `books` (to list a page without JOINs).
//! - FTS5 with `remove_diacritics 2`: "garcia" matches "García".
//! - One index per UI sort order, so pagination costs O(page).

use rusqlite::functions::FunctionFlags;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row, ToSql, Transaction};

use crate::formats::util::{author_sort_key, sort_key};
use crate::{
    Media,
    AuthorEntry, Book, BookId, BookQuery, BookSummary, Format, LibraryStats, Metadata, Page, ReadingProgress, Result,
    Shelf, SortBy,
};

/// Separator for denormalised lists (a control character that never appears in names).
pub const SEP: char = '\u{1f}';

const SCHEMA_V1: &str = r#"
CREATE TABLE books (
    id            INTEGER PRIMARY KEY,
    path          TEXT    NOT NULL UNIQUE,
    format        TEXT    NOT NULL,
    size          INTEGER NOT NULL,
    mtime         INTEGER NOT NULL,
    fingerprint   TEXT    NOT NULL,
    title         TEXT    NOT NULL,
    sort_title    TEXT    NOT NULL,
    authors       TEXT    NOT NULL DEFAULT '',
    author_sort   TEXT    NOT NULL DEFAULT '',
    tags          TEXT    NOT NULL DEFAULT '',
    series        TEXT,
    series_index  REAL,
    publisher     TEXT,
    language      TEXT,
    isbn          TEXT,
    published     TEXT,
    description   TEXT,
    page_count    INTEGER,
    cover_key     TEXT,
    added_at      INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL,
    missing       INTEGER NOT NULL DEFAULT 0,
    favorite      INTEGER NOT NULL DEFAULT 0,
    rating        INTEGER,
    user_edited   INTEGER NOT NULL DEFAULT 0,
    scan_error    TEXT
);
-- `missing` comes first in every sort index, so `missing = 0` and the
-- ORDER BY are served by the same index (no in-memory sort).
CREATE INDEX books_by_title   ON books(missing, sort_title, id);
CREATE INDEX books_by_author  ON books(missing, author_sort, sort_title, id);
CREATE INDEX books_by_added   ON books(missing, added_at DESC, id DESC);
CREATE INDEX books_by_series  ON books(missing, series IS NULL, series COLLATE NOCASE, series_index, sort_title);
CREATE INDEX books_by_format  ON books(missing, format, sort_title, id);
CREATE INDEX books_fingerprint ON books(fingerprint);
CREATE INDEX books_favorite   ON books(favorite, sort_title) WHERE favorite = 1;

CREATE TABLE authors (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL UNIQUE COLLATE NOCASE,
    sort_name TEXT NOT NULL
);
CREATE INDEX authors_sort ON authors(sort_name);

CREATE TABLE book_authors (
    book_id   INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    author_id INTEGER NOT NULL REFERENCES authors(id) ON DELETE CASCADE,
    position  INTEGER NOT NULL,
    PRIMARY KEY (book_id, author_id)
) WITHOUT ROWID;
CREATE INDEX book_authors_author ON book_authors(author_id, book_id);

CREATE TABLE tags (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);
CREATE TABLE book_tags (
    book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    tag_id  INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (book_id, tag_id)
) WITHOUT ROWID;
CREATE INDEX book_tags_tag ON book_tags(tag_id, book_id);

CREATE TABLE progress (
    book_id    INTEGER PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
    locator    TEXT    NOT NULL,
    percent    REAL    NOT NULL,
    finished   INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);
CREATE INDEX progress_recent ON progress(updated_at DESC);

CREATE TABLE bookmarks (
    id         INTEGER PRIMARY KEY,
    book_id    INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    locator    TEXT    NOT NULL,
    note       TEXT,
    highlight  TEXT,
    color      TEXT,
    created_at INTEGER NOT NULL
);
CREATE INDEX bookmarks_book ON bookmarks(book_id, created_at);

CREATE TABLE shelves (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE COLLATE NOCASE,
    created_at INTEGER NOT NULL
);
CREATE TABLE shelf_books (
    shelf_id INTEGER NOT NULL REFERENCES shelves(id) ON DELETE CASCADE,
    book_id  INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (shelf_id, book_id)
) WITHOUT ROWID;
CREATE INDEX shelf_books_book ON shelf_books(book_id);

CREATE VIRTUAL TABLE books_fts USING fts5(
    title, authors, series, tags, description,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '2 3'
);
"#;

/// v2: full edition metadata, and generated statistics per book.
const SCHEMA_V2: &str = r#"
ALTER TABLE books ADD COLUMN subtitle       TEXT;
ALTER TABLE books ADD COLUMN contributors   TEXT;  -- JSON [{name, role}]
ALTER TABLE books ADD COLUMN identifiers    TEXT;  -- JSON [{scheme, value}]
ALTER TABLE books ADD COLUMN rights         TEXT;
ALTER TABLE books ADD COLUMN source         TEXT;
ALTER TABLE books ADD COLUMN modified       TEXT;
ALTER TABLE books ADD COLUMN format_version TEXT;

CREATE TABLE book_stats (
    book_id     INTEGER PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
    fingerprint TEXT    NOT NULL,   -- file the numbers belong to
    words       INTEGER NOT NULL,
    characters  INTEGER NOT NULL,
    chapters    INTEGER NOT NULL,
    images      INTEGER NOT NULL,
    analyzed_at INTEGER NOT NULL
);
"#;

/// v3: highlights and bookmarks share the `bookmarks` table (`highlight`
/// holds the passage text).
const SCHEMA_V3: &str = r#"
ALTER TABLE bookmarks ADD COLUMN kind       TEXT    NOT NULL DEFAULT 'highlight';
ALTER TABLE bookmarks ADD COLUMN chapter    TEXT;
ALTER TABLE bookmarks ADD COLUMN percent    REAL    NOT NULL DEFAULT 0;
ALTER TABLE bookmarks ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0;
CREATE INDEX bookmarks_recent ON bookmarks(created_at DESC, id DESC);
"#;

/// v4: no schema change; title sort keys are recomputed (see `migrate`).
const SCHEMA_V4: &str = "";

/// v5: no schema change; books without authors get one from their path
/// when it names one (see `infer_missing_authors`).
const SCHEMA_V5: &str = "";

/// v6: reading time per book and day, and when a book was finished.
const SCHEMA_V6: &str = r#"
CREATE TABLE reading_log (
    book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    day     TEXT    NOT NULL,           -- local date, YYYY-MM-DD (the UI's clock)
    seconds INTEGER NOT NULL DEFAULT 0,
    pages   INTEGER NOT NULL DEFAULT 0, -- pages turned
    PRIMARY KEY (book_id, day)
) WITHOUT ROWID;
CREATE INDEX reading_log_day ON reading_log(day);

ALTER TABLE progress ADD COLUMN finished_at INTEGER;
UPDATE progress SET finished_at = updated_at WHERE finished = 1;
CREATE INDEX progress_finished ON progress(finished_at) WHERE finished = 1;
"#;

/// v7: no schema change; comics get series, number and authors from their
/// file and folder names (see `name_comics`).
const SCHEMA_V7: &str = "";

/// v8: no schema change; files with several chapters get their series (see
/// `name_chapters`).
const SCHEMA_V8: &str = "";

/// v9: small indexes so that lists over many books (search results, subjects,
/// languages) need not read whole rows, which carry the description.
const SCHEMA_V9: &str = r#"
CREATE INDEX IF NOT EXISTS books_live ON books(id, missing);
CREATE INDEX IF NOT EXISTS books_by_language ON books(missing, language);
ANALYZE;
"#;

const MIGRATIONS: &[&str] = &[SCHEMA_V1, SCHEMA_V2, SCHEMA_V3, SCHEMA_V4, SCHEMA_V5, SCHEMA_V6, SCHEMA_V7, SCHEMA_V8, SCHEMA_V9];

/// "Leviatán - 01-10.pdf" used to be "01-10" by "Leviatán". Only books whose
/// title and author are still those are named again.
fn name_chapters(tx: &Transaction) -> Result<usize> {
    use crate::formats::util::{fill_chapters, fill_from_filename};
    let ids: Vec<BookId> = {
        let mut stmt = tx.prepare("SELECT id FROM books WHERE series IS NULL AND user_edited = 0 AND title GLOB '[0-9]*-[0-9]*'")?;
        let ids = stmt.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        ids
    };
    let mut changed = 0;
    for id in ids {
        let book = get_book(tx, id)?;
        let path = std::path::Path::new(&book.path);
        let mut before = Metadata::default();
        fill_from_filename(&mut before, path);
        if book.metadata.title != before.title || book.metadata.authors != before.authors {
            continue;
        }
        let mut m = Metadata { title: None, authors: Vec::new(), ..book.metadata };
        if !fill_chapters(&mut m, path) {
            continue;
        }
        crate::formats::util::normalize_metadata(&mut m);
        write_metadata(tx, id, &m)?;
        tx.execute("UPDATE books SET user_edited = 0, updated_at = ?2 WHERE id = ?1", params![id, book.updated_at])?;
        changed += 1;
    }
    Ok(changed)
}

/// Comics already in the library were named like books ("Crossed - Badlands
/// 001" gave the author "Crossed"). Reads their names again as comics. Only
/// what came from the name changes: ComicInfo.xml details and edits stay.
fn name_comics(tx: &Transaction) -> Result<usize> {
    use crate::formats::util::{fill_comic_from_path, fill_from_path};
    let ids: Vec<BookId> = {
        let mut stmt = tx.prepare("SELECT id FROM books WHERE format IN ('cbz', 'cbr') AND series IS NULL AND user_edited = 0")?;
        let ids = stmt.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        ids
    };
    let mut changed = 0;
    for id in ids {
        let book = get_book(tx, id)?;
        let path = std::path::Path::new(&book.path);
        let mut as_book = Metadata::default();
        fill_from_path(&mut as_book, path);
        let mut m = book.metadata.clone();
        if m.title == as_book.title {
            m.title = None;
        }
        if m.authors == as_book.authors {
            m.authors.clear();
        }
        fill_comic_from_path(&mut m, path);
        if m.series.is_none() && m.title == book.metadata.title && m.authors == book.metadata.authors {
            continue;
        }
        crate::formats::util::normalize_metadata(&mut m);
        write_metadata(tx, id, &m)?;
        // Not an edit by the user: later scans may still update it.
        tx.execute("UPDATE books SET user_edited = 0, updated_at = ?2 WHERE id = ?1", params![id, book.updated_at])?;
        changed += 1;
    }
    Ok(changed)
}

/// Gives authorless books the author named by their folder or file name.
/// Books edited by hand are left alone; a book whose file could not be
/// read also gets its title re-read from the file name.
fn infer_missing_authors(tx: &Transaction) -> Result<usize> {
    let rows: Vec<(BookId, String, String, bool)> = {
        let mut stmt = tx.prepare(
            "SELECT id, path, title, scan_error IS NOT NULL FROM books b
             WHERE user_edited = 0 AND NOT EXISTS (SELECT 1 FROM book_authors ba WHERE ba.book_id = b.id)",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
        rows
    };
    let mut ins_author = tx.prepare("INSERT INTO authors(name, sort_name) VALUES (?1, ?2) ON CONFLICT(name) DO NOTHING")?;
    let mut get_author = tx.prepare("SELECT id FROM authors WHERE name = ?1")?;
    let mut link = tx.prepare("INSERT OR IGNORE INTO book_authors(book_id, author_id, position) VALUES (?1, ?2, 0)")?;
    let mut update = tx.prepare("UPDATE books SET title = ?2, sort_title = ?3, authors = ?4, author_sort = ?5 WHERE id = ?1")?;
    let mut fts = tx.prepare("UPDATE books_fts SET title = ?2, authors = ?3 WHERE rowid = ?1")?;
    let mut changed = 0;
    for (id, path, title, unreadable) in rows {
        let mut m = Metadata { title: (!unreadable).then_some(title), ..Default::default() };
        crate::formats::util::fill_from_path(&mut m, std::path::Path::new(&path));
        let (Some(author), Some(title)) = (m.authors.into_iter().next(), m.title) else { continue };
        ins_author.execute(params![author, author_sort_key(&author)])?;
        let aid: i64 = get_author.query_row([&author], |r| r.get(0))?;
        link.execute(params![id, aid])?;
        update.execute(params![id, title, sort_key(&title), author, author_sort_key(&author)])?;
        fts.execute(params![id, title, author])?;
        changed += 1;
    }
    Ok(changed)
}

/// Recomputes every title sort key, after the key format changed.
fn recompute_sort_titles(tx: &Transaction) -> Result<()> {
    let rows: Vec<(BookId, String)> = {
        let mut stmt = tx.prepare("SELECT id, title FROM books")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        rows
    };
    let mut update = tx.prepare("UPDATE books SET sort_title = ?2 WHERE id = ?1")?;
    for (id, title) in rows {
        update.execute(params![id, sort_key(&title)])?;
    }
    Ok(())
}

/// Limits for annotation fields, against runaway selections.
const MAX_ANNOTATION_TEXT: usize = 20_000;
const MAX_LOCATOR: usize = 4_096;

fn clip(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => s[..i].to_owned(),
        None => s.to_owned(),
    }
}

fn to_json<T: serde::Serialize>(v: &[T]) -> Option<String> {
    (!v.is_empty()).then(|| serde_json::to_string(v).unwrap_or_default())
}

fn from_json<T: serde::de::DeserializeOwned>(s: Option<String>) -> Vec<T> {
    s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn open(path: &std::path::Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    configure(&conn)?;
    Ok(conn)
}

/// Every connection: 32 MB of page cache and 128 MB of the file mapped.
/// With several readers open, more makes the app look heavy (all of it
/// counts as its memory) without making queries faster.
pub fn configure(conn: &Connection) -> Result<()> {
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -32768;
         PRAGMA mmap_size = 134217728;
         PRAGMA journal_size_limit = 67108864;",
    )?;
    // fold('Cortázar') = 'cortazar': names are found however they are typed.
    conn.create_scalar_function("fold", 1, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |ctx| {
        Ok(ctx.get::<Option<String>>(0)?.map(|s| fold(&s)))
    })?;
    Ok(())
}

/// Lower case without accents, to compare names: `fold("Cortázar") == "cortazar"`.
pub fn fold(s: &str) -> String {
    crate::formats::util::fold_diacritics(&s.to_lowercase())
}

/// A LIKE pattern finding `text` anywhere, folded; `%` and `_` are taken as
/// they are typed, not as wildcards.
fn anywhere(text: Option<&str>) -> String {
    format!("%{}%", fold(text.unwrap_or("").trim()).replace(['%', '_'], ""))
}

pub fn migrate(conn: &mut Connection) -> Result<()> {
    let version = conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? as usize;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        if i + 1 == 4 {
            recompute_sort_titles(&tx)?;
        }
        if i + 1 == 5 {
            let n = infer_missing_authors(&tx)?;
            tracing::info!("authors taken from file paths: {n}");
        }
        if i + 1 == 7 {
            let n = name_comics(&tx)?;
            tracing::info!("comics named from their files: {n}");
        }
        if i + 1 == 8 {
            let n = name_chapters(&tx)?;
            tracing::info!("files with several chapters named: {n}");
        }
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

// ───────────────────────────── Writes (scanner) ─────────────────────────────

/// Scanner output for one file.
#[derive(Debug, Clone)]
pub struct ScannedBook {
    pub path: String,
    pub format: Format,
    pub size: u64,
    pub mtime: i64,
    pub fingerprint: String,
    pub metadata: Metadata,
    pub cover_key: Option<String>,
    pub error: Option<String>,
    /// When the book counts as added; `None` means now. The first import of a
    /// library uses file dates, so "recently added" is meaningful from day one.
    pub added_at: Option<i64>,
}

/// Minimal state of a known book, for incremental scans.
#[derive(Debug, Clone)]
pub struct KnownFile {
    pub id: BookId,
    pub size: u64,
    pub mtime: i64,
    pub missing: bool,
    /// Audiobooks have folders of their own.
    pub audio: bool,
}

pub fn known_files(conn: &Connection) -> Result<std::collections::HashMap<String, KnownFile>> {
    let mut stmt = conn.prepare("SELECT path, id, size, mtime, missing, format = 'audio' FROM books")?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, KnownFile { id: r.get(1)?, size: r.get::<_, i64>(2)? as u64, mtime: r.get(3)?, missing: r.get(4)?, audio: r.get(5)? }))
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Inserts or updates by path. If a new file matches a missing book by
/// fingerprint it is treated as a move/rename and keeps the id (and hence
/// progress, shelves, favourites…).
pub fn upsert_scanned(tx: &Transaction, b: &ScannedBook) -> Result<(BookId, bool)> {
    let now = now();
    let existing: Option<(BookId, bool)> = tx
        .query_row("SELECT id, user_edited FROM books WHERE path = ?1", [&b.path], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let existing = match existing {
        Some(e) => Some(e),
        None => tx
            .query_row(
                "SELECT id, user_edited FROM books WHERE fingerprint = ?1 AND missing = 1 LIMIT 1",
                [&b.fingerprint],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?,
    };
    let m = &b.metadata;
    let title = m.title.clone().unwrap_or_else(|| "Untitled".into());
    let authors_joined = m.authors.join(&SEP.to_string());
    let author_sort = m.authors.first().map(|a| author_sort_key(a)).unwrap_or_default();
    let tags_joined = m.tags.join(&SEP.to_string());

    let (id, is_new) = match existing {
        Some((id, true)) => {
            // User-edited metadata: only update file data.
            tx.execute(
                "UPDATE books SET path=?2, format=?3, size=?4, mtime=?5, fingerprint=?6, missing=0,
                 cover_key=COALESCE(cover_key, ?7), updated_at=?8, scan_error=?9 WHERE id=?1",
                params![id, b.path, b.format.as_str(), b.size as i64, b.mtime, b.fingerprint, b.cover_key, now, b.error],
            )?;
            return Ok((id, false));
        }
        Some((id, false)) => {
            tx.execute(
                "UPDATE books SET path=?2, format=?3, size=?4, mtime=?5, fingerprint=?6, title=?7, sort_title=?8,
                   authors=?9, author_sort=?10, tags=?11, series=?12, series_index=?13, publisher=?14, language=?15,
                   isbn=?16, published=?17, description=?18, page_count=?19, cover_key=?20, updated_at=?21,
                   missing=0, scan_error=?22, subtitle=?23, contributors=?24, identifiers=?25, rights=?26,
                   source=?27, modified=?28, format_version=?29
                 WHERE id=?1",
                params![
                    id, b.path, b.format.as_str(), b.size as i64, b.mtime, b.fingerprint, title, sort_key(&title),
                    authors_joined, author_sort, tags_joined, m.series, m.series_index, m.publisher, m.language,
                    m.isbn, m.published, m.description, m.page_count, b.cover_key, now, b.error, m.subtitle,
                    to_json(&m.contributors), to_json(&m.identifiers), m.rights, m.source, m.modified,
                    m.format_version
                ],
            )?;
            (id, false)
        }
        None => {
            tx.execute(
                "INSERT INTO books (path, format, size, mtime, fingerprint, title, sort_title, authors, author_sort,
                   tags, series, series_index, publisher, language, isbn, published, description, page_count,
                   cover_key, added_at, updated_at, scan_error, subtitle, contributors, identifiers, rights,
                   source, modified, format_version)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,
                   ?25,?26,?27,?28,?29)",
                params![
                    b.path, b.format.as_str(), b.size as i64, b.mtime, b.fingerprint, title, sort_key(&title),
                    authors_joined, author_sort, tags_joined, m.series, m.series_index, m.publisher, m.language,
                    m.isbn, m.published, m.description, m.page_count, b.cover_key, b.added_at.unwrap_or(now), now,
                    b.error, m.subtitle, to_json(&m.contributors), to_json(&m.identifiers), m.rights, m.source,
                    m.modified, m.format_version
                ],
            )?;
            (tx.last_insert_rowid(), true)
        }
    };
    set_relations(tx, id, m, is_new)?;
    Ok((id, is_new))
}

/// Rewrites a book's authors, tags and FTS entry.
fn set_relations(tx: &Transaction, id: BookId, m: &Metadata, is_new: bool) -> Result<()> {
    if !is_new {
        tx.execute("DELETE FROM book_authors WHERE book_id=?1", [id])?;
        tx.execute("DELETE FROM book_tags WHERE book_id=?1", [id])?;
        tx.execute("DELETE FROM books_fts WHERE rowid=?1", [id])?;
    }
    {
        let mut ins_author = tx.prepare_cached("INSERT INTO authors(name, sort_name) VALUES (?1, ?2) ON CONFLICT(name) DO NOTHING")?;
        let mut get_author = tx.prepare_cached("SELECT id FROM authors WHERE name = ?1")?;
        let mut link = tx.prepare_cached("INSERT OR IGNORE INTO book_authors(book_id, author_id, position) VALUES (?1,?2,?3)")?;
        for (pos, a) in m.authors.iter().enumerate() {
            ins_author.execute(params![a, author_sort_key(a)])?;
            let aid: i64 = get_author.query_row([a], |r| r.get(0))?;
            link.execute(params![id, aid, pos as i64])?;
        }
    }
    {
        let mut ins_tag = tx.prepare_cached("INSERT INTO tags(name) VALUES (?1) ON CONFLICT(name) DO NOTHING")?;
        let mut get_tag = tx.prepare_cached("SELECT id FROM tags WHERE name = ?1")?;
        let mut link = tx.prepare_cached("INSERT OR IGNORE INTO book_tags(book_id, tag_id) VALUES (?1,?2)")?;
        for t in &m.tags {
            ins_tag.execute([t])?;
            let tid: i64 = get_tag.query_row([t], |r| r.get(0))?;
            link.execute(params![id, tid])?;
        }
    }
    tx.prepare_cached("INSERT INTO books_fts(rowid, title, authors, series, tags, description) VALUES (?1,?2,?3,?4,?5,?6)")?
        .execute(params![
            id,
            m.title.as_deref().unwrap_or(""),
            m.authors.join(" "),
            m.series.as_deref().unwrap_or(""),
            m.tags.join(" "),
            m.description.as_deref().unwrap_or("")
        ])?;
    Ok(())
}

/// The book is another file from now on, made from its own; everything else
/// about it stays.
pub fn change_file(conn: &mut Connection, id: BookId, path: &std::path::Path, format: Format, size: u64, mtime: i64, fingerprint: &str) -> Result<()> {
    let path = path.to_string_lossy();
    let tx = conn.transaction()?;
    // A scan may have found the new file already, as a book of its own.
    let found: Option<BookId> = tx.query_row("SELECT id FROM books WHERE path = ?1 AND id <> ?2", params![path, id], |r| r.get(0)).optional()?;
    if let Some(other) = found {
        tx.execute("DELETE FROM books_fts WHERE rowid = ?1", [other])?;
        tx.execute("DELETE FROM books WHERE id = ?1", [other])?;
    }
    tx.execute(
        "UPDATE books SET path=?2, format=?3, size=?4, mtime=?5, fingerprint=?6, missing=0, updated_at=?7, scan_error=NULL WHERE id=?1",
        params![id, path, format.as_str(), size as i64, mtime, fingerprint, now()],
    )?;
    tx.commit()?;
    Ok(())
}

/// The book's file is somewhere else now; nothing else about it changes.
pub fn set_path(conn: &mut Connection, id: BookId, path: &std::path::Path, mtime: Option<i64>) -> Result<()> {
    let path = path.to_string_lossy();
    let tx = conn.transaction()?;
    // The watcher may have found it there already, as a book of its own.
    let found: Option<BookId> = tx.query_row("SELECT id FROM books WHERE path = ?1 AND id <> ?2", params![path, id], |r| r.get(0)).optional()?;
    if let Some(other) = found {
        tx.execute("DELETE FROM books_fts WHERE rowid = ?1", [other])?;
        tx.execute("DELETE FROM books WHERE id = ?1", [other])?;
    }
    tx.execute("UPDATE books SET path=?2, mtime=COALESCE(?3, mtime), missing=0 WHERE id=?1", params![id, path, mtime])?;
    tx.commit()?;
    Ok(())
}

pub fn mark_missing(tx: &Transaction, ids: &[BookId]) -> Result<()> {
    let mut stmt = tx.prepare_cached("UPDATE books SET missing = 1 WHERE id = ?1")?;
    for id in ids {
        stmt.execute([id])?;
    }
    Ok(())
}

/// Deletes authors and tags left without books.
pub fn gc_orphans(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DELETE FROM authors WHERE id NOT IN (SELECT author_id FROM book_authors);
         DELETE FROM tags WHERE id NOT IN (SELECT tag_id FROM book_tags);",
    )?;
    Ok(())
}

/// Manual metadata edit: sets `user_edited` so a rescan never overwrites it.
pub fn update_metadata(conn: &mut Connection, id: BookId, m: &Metadata) -> Result<()> {
    let tx = conn.transaction()?;
    write_metadata(&tx, id, m)?;
    tx.commit()?;
    Ok(())
}

/// The same change in many books at once: only what is set here changes.
pub fn edit_many(conn: &mut Connection, ids: &[BookId], edit: &crate::BulkEdit) -> Result<usize> {
    let given = |v: &Option<String>| v.as_ref().map(|s| Some(s.trim().to_owned()).filter(|s| !s.is_empty()));
    let tx = conn.transaction()?;
    let mut changed = 0;
    for (i, id) in ids.iter().enumerate() {
        let before = get_book(&tx, *id)?.metadata;
        let mut m = before.clone();
        if let Some(a) = edit.authors.as_ref().filter(|a| !a.is_empty()) {
            m.authors = a.clone();
        }
        if let Some(s) = given(&edit.series) {
            if s.is_none() {
                m.series_index = None;
            }
            m.series = s;
        }
        if let (Some(first), Some(_)) = (edit.number_from, &m.series) {
            m.series_index = Some(first + i as f64);
        }
        if let Some(l) = given(&edit.language) {
            m.language = l;
        }
        if let Some(p) = given(&edit.publisher) {
            m.publisher = p;
        }
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        m.tags.retain(|t| !edit.remove_tags.iter().any(|r| same(r, t)));
        for t in &edit.add_tags {
            if !m.tags.iter().any(|x| same(x, t)) {
                m.tags.push(t.clone());
            }
        }
        crate::formats::util::normalize_metadata(&mut m);
        if m != before {
            write_metadata(&tx, *id, &m)?;
            changed += 1;
        }
    }
    tx.commit()?;
    Ok(changed)
}

pub(crate) fn write_metadata(tx: &Transaction, id: BookId, m: &Metadata) -> Result<()> {
    let title = m.title.clone().unwrap_or_else(|| "Untitled".into());
    let n = tx.execute(
        "UPDATE books SET title=?2, sort_title=?3, authors=?4, author_sort=?5, tags=?6, series=?7, series_index=?8,
           publisher=?9, language=?10, isbn=?11, published=?12, description=?13, user_edited=1, updated_at=?14,
           subtitle=?15, contributors=?16, identifiers=?17, rights=?18, source=?19
         WHERE id=?1",
        params![
            id, title, sort_key(&title), m.authors.join(&SEP.to_string()),
            m.authors.first().map(|a| author_sort_key(a)).unwrap_or_default(), m.tags.join(&SEP.to_string()),
            m.series, m.series_index, m.publisher, m.language, m.isbn, m.published, m.description, now(),
            m.subtitle, to_json(&m.contributors), to_json(&m.identifiers), m.rights, m.source
        ],
    )?;
    if n == 0 {
        return Err(crate::Error::NotFound(format!("book {id}")));
    }
    set_relations(tx, id, m, false)?;
    Ok(())
}

// ───────────────────────────── Reads (UI) ─────────────────────────────

pub(crate) fn split_list(s: String) -> Vec<String> {
    if s.is_empty() { Vec::new() } else { s.split(SEP).map(str::to_owned).collect() }
}

pub(crate) fn parse_format(s: String) -> Format {
    Format::parse(&s).unwrap_or(Format::Epub)
}

pub(crate) const SUMMARY_COLS: &str =
    "b.id, b.title, b.authors, b.series, b.series_index, b.format, b.cover_key, p.percent, b.favorite";

pub(crate) fn row_to_summary(r: &Row) -> rusqlite::Result<BookSummary> {
    let cover_key: Option<String> = r.get(6)?;
    Ok(BookSummary {
        id: r.get(0)?,
        title: r.get(1)?,
        authors: split_list(r.get(2)?),
        series: r.get(3)?,
        series_index: r.get(4)?,
        format: parse_format(r.get(5)?),
        has_cover: cover_key.is_some(),
        cover_key,
        progress: r.get(7)?,
        favorite: r.get(8)?,
    })
}

/// Turns free user text into a safe FTS5 query: every word quoted and
/// prefix-matched (`"tolk"*`), all of them required.
pub fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .take(16)
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect();
    if terms.is_empty() {
        return None;
    }
    // A single letter matches nearly every description: look only at
    // titles, authors and series until there is more to go on.
    let short = text.split(|c: char| !c.is_alphanumeric()).all(|t| t.chars().count() <= 1);
    let joined = terms.join(" AND ");
    Some(if short { format!("{{title authors series}} : ({joined})") } else { joined })
}

pub fn list_books(conn: &Connection, q: &BookQuery) -> Result<Page<BookSummary>> {
    let mut joins = String::from(" LEFT JOIN progress p ON p.book_id = b.id");
    let mut wheres: Vec<String> = Vec::new();
    let mut args: Vec<Box<dyn ToSql>> = Vec::new();
    let mut relevance = false;

    if let Some(fts) = q.text.as_deref().and_then(fts_query) {
        joins.push_str(" JOIN books_fts f ON f.rowid = b.id");
        wheres.push("books_fts MATCH ?".into());
        args.push(Box::new(fts));
        relevance = true;
    }
    if let Some(a) = q.author_id {
        wheres.push("b.id IN (SELECT book_id FROM book_authors WHERE author_id = ?)".into());
        args.push(Box::new(a));
    }
    if let Some(s) = &q.series {
        wheres.push("b.series = ? COLLATE NOCASE".into());
        args.push(Box::new(s.clone()));
    }
    if let Some(t) = &q.tag {
        wheres.push("b.id IN (SELECT bt.book_id FROM book_tags bt JOIN tags t ON t.id = bt.tag_id WHERE t.name = ?)".into());
        args.push(Box::new(t.clone()));
    }
    if let Some(s) = q.shelf_id {
        wheres.push("b.id IN (SELECT book_id FROM shelf_books WHERE shelf_id = ?)".into());
        args.push(Box::new(s));
    }
    if let Some(f) = q.format {
        wheres.push("b.format = ?".into());
        args.push(Box::new(f.as_str()));
    }
    if let Some(m) = q.media {
        wheres.push(if m == Media::Audiobooks { "b.format = 'audio'" } else { "b.format <> 'audio'" }.into());
    }
    if q.favorites_only {
        wheres.push("b.favorite = 1".into());
    }
    if q.reading_only {
        wheres.push("p.book_id IS NOT NULL AND p.finished = 0".into());
    }
    if let Some(lang) = q.language.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
        wheres.push("lower(b.language) = lower(?)".into());
        args.push(Box::new(lang.to_owned()));
    }
    if q.finished_only {
        wheres.push("p.finished = 1".into());
    }
    if !q.include_missing {
        wheres.push("b.missing = 0".into());
    }
    let where_sql = if wheres.is_empty() { String::new() } else { format!(" WHERE {}", wheres.join(" AND ")) };

    let order = match q.sort {
        SortBy::Relevance if relevance => "bm25(books_fts, 10.0, 5.0, 3.0, 2.0, 1.0), b.sort_title",
        SortBy::Title | SortBy::Relevance => "b.sort_title, b.id",
        SortBy::Author => "b.author_sort, b.sort_title, b.id",
        SortBy::Series => "b.series IS NULL, b.series COLLATE NOCASE, b.series_index, b.sort_title",
        SortBy::AddedDesc => "b.added_at DESC, b.id DESC",
        SortBy::RecentlyRead => "p.updated_at IS NULL, p.updated_at DESC, b.sort_title",
    };
    let limit = if q.limit == 0 { 100 } else { q.limit.min(1000) };

    // The JOIN with progress only affects the count when filtering by "reading".
    let count_joins = if q.reading_only || q.finished_only { joins.clone() } else { joins.replace(" LEFT JOIN progress p ON p.book_id = b.id", "") };
    let count_sql = format!("SELECT COUNT(*) FROM books b{count_joins}{where_sql}");
    let total: i64 = conn.prepare_cached(&count_sql)?.query_row(params_from_iter(args.iter()), |r| r.get(0))?;

    let sql = format!("SELECT {SUMMARY_COLS} FROM books b{joins}{where_sql} ORDER BY {order} LIMIT {limit} OFFSET {}", q.offset);
    let mut stmt = conn.prepare_cached(&sql)?;
    let items = stmt.query_map(params_from_iter(args.iter()), row_to_summary)?.collect::<std::result::Result<_, _>>()?;
    Ok(Page { items, total: total as u64, offset: q.offset })
}

pub fn get_book(conn: &Connection, id: BookId) -> Result<Book> {
    conn.query_row(
        "SELECT b.id, b.path, b.format, b.size, b.fingerprint, b.title, b.authors, b.tags, b.series, b.series_index,
                b.publisher, b.language, b.isbn, b.published, b.description, b.page_count, b.cover_key, b.added_at,
                b.updated_at, b.missing, b.favorite, b.rating, p.locator, p.percent, p.updated_at, p.finished,
                b.subtitle, b.contributors, b.identifiers, b.rights, b.source, b.modified, b.format_version
         FROM books b LEFT JOIN progress p ON p.book_id = b.id WHERE b.id = ?1",
        [id],
        |r| {
            let cover_key: Option<String> = r.get(16)?;
            let locator: Option<String> = r.get(22)?;
            Ok(Book {
                id: r.get(0)?,
                path: r.get(1)?,
                format: parse_format(r.get(2)?),
                size: r.get::<_, i64>(3)? as u64,
                fingerprint: r.get(4)?,
                metadata: Metadata {
                    title: r.get(5)?,
                    authors: split_list(r.get(6)?),
                    tags: split_list(r.get(7)?),
                    series: r.get(8)?,
                    series_index: r.get(9)?,
                    publisher: r.get(10)?,
                    language: r.get(11)?,
                    isbn: r.get(12)?,
                    published: r.get(13)?,
                    description: r.get(14)?,
                    page_count: r.get(15)?,
                    subtitle: r.get(26)?,
                    contributors: from_json(r.get(27)?),
                    identifiers: from_json(r.get(28)?),
                    rights: r.get(29)?,
                    source: r.get(30)?,
                    modified: r.get(31)?,
                    format_version: r.get(32)?,
                },
                has_cover: cover_key.is_some(),
                cover_key,
                added_at: r.get(17)?,
                updated_at: r.get(18)?,
                missing: r.get(19)?,
                favorite: r.get(20)?,
                rating: r.get(21)?,
                progress: match locator {
                    Some(locator) => Some(ReadingProgress { locator, percent: r.get(23)?, updated_at: r.get(24)?, finished: r.get(25)? }),
                    None => None,
                },
            })
        },
    )
    .optional()?
    .ok_or_else(|| crate::Error::NotFound(format!("book {id}")))
}

pub fn set_progress(conn: &Connection, id: BookId, locator: &str, percent: f64, finished: bool) -> Result<()> {
    conn.execute(
        "INSERT INTO progress(book_id, locator, percent, finished, updated_at, finished_at)
         VALUES (?1,?2,?3,?4,?5, CASE WHEN ?4 THEN ?5 END)
         ON CONFLICT(book_id) DO UPDATE SET locator=excluded.locator, percent=excluded.percent,
           finished=excluded.finished, updated_at=excluded.updated_at,
           finished_at = CASE WHEN NOT excluded.finished THEN NULL
                              WHEN progress.finished AND progress.finished_at IS NOT NULL THEN progress.finished_at
                              ELSE excluded.updated_at END",
        params![id, locator, percent.clamp(0.0, 1.0), finished, now()],
    )?;
    Ok(())
}

/// Authors whose name holds `text` anywhere, those starting with it first.
pub fn list_authors(conn: &Connection, text: Option<&str>, offset: u32, limit: u32) -> Result<Page<AuthorEntry>> {
    let pattern = anywhere(text);
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM authors WHERE fold(name) LIKE ?1", [&pattern], |r| r.get(0))?;
    let mut stmt = conn.prepare_cached(
        "SELECT a.id, a.name, (SELECT COUNT(*) FROM book_authors ba WHERE ba.author_id = a.id)
         FROM authors a WHERE fold(a.name) LIKE ?1
         ORDER BY fold(a.name) LIKE substr(?1, 2) DESC, a.sort_name LIMIT ?2 OFFSET ?3",
    )?;
    let items = stmt
        .query_map(params![pattern, limit.clamp(1, 1000), offset], |r| {
            Ok(AuthorEntry { id: r.get(0)?, name: r.get(1)?, book_count: r.get::<_, i64>(2)? as u64 })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(Page { items, total: total as u64, offset })
}

/// Series whose name holds `text` anywhere.
pub fn list_series(conn: &Connection, text: Option<&str>, offset: u32, limit: u32) -> Result<Page<(String, u64)>> {
    let pattern = anywhere(text);
    let total: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT series COLLATE NOCASE) FROM books WHERE series IS NOT NULL AND missing = 0 AND fold(series) LIKE ?1",
        [&pattern],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare_cached(
        "SELECT series, COUNT(*) FROM books WHERE series IS NOT NULL AND missing = 0 AND fold(series) LIKE ?1
         GROUP BY series COLLATE NOCASE ORDER BY series COLLATE NOCASE LIMIT ?2 OFFSET ?3",
    )?;
    let items = stmt
        .query_map(params![pattern, limit.clamp(1, 1000), offset], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64)))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(Page { items, total: total as u64, offset })
}

/// Stats for a book, only if they were computed from its current file.
pub fn get_stats(conn: &Connection, id: BookId) -> Result<Option<crate::BookStats>> {
    Ok(conn
        .query_row(
            "SELECT s.words, s.characters, s.chapters, s.images FROM book_stats s JOIN books b ON b.id = s.book_id
             WHERE s.book_id = ?1 AND s.fingerprint = b.fingerprint",
            [id],
            |r| {
                Ok(crate::BookStats::new(
                    r.get::<_, i64>(0)? as u64,
                    r.get::<_, i64>(1)? as u64,
                    r.get(2)?,
                    r.get(3)?,
                ))
            },
        )
        .optional()?)
}

pub fn put_stats(conn: &Connection, id: BookId, fingerprint: &str, s: &crate::BookStats) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO book_stats(book_id, fingerprint, words, characters, chapters, images, analyzed_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![id, fingerprint, s.words as i64, s.characters as i64, s.chapters, s.images, now()],
    )?;
    Ok(())
}

// ───────────────────────────── Annotations ─────────────────────────────

const ANNOTATION_COLS: &str =
    "a.id, a.book_id, a.kind, a.locator, a.highlight, a.note, a.color, a.chapter, a.percent, a.created_at, a.updated_at";

fn annotation_from_row(r: &Row) -> rusqlite::Result<crate::Annotation> {
    let kind: String = r.get(2)?;
    Ok(crate::Annotation {
        id: r.get(0)?,
        book_id: r.get(1)?,
        kind: if kind == "bookmark" { crate::AnnotationKind::Bookmark } else { crate::AnnotationKind::Highlight },
        locator: r.get(3)?,
        text: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
        note: r.get(5)?,
        color: r.get(6)?,
        chapter: r.get(7)?,
        percent: r.get(8)?,
        created_at: r.get(9)?,
        updated_at: r.get(10)?,
    })
}

pub fn add_annotation(conn: &Connection, a: &crate::NewAnnotation) -> Result<i64> {
    if a.locator.is_empty() || a.locator.len() > MAX_LOCATOR {
        return Err(crate::Error::corrupt("annotation", "invalid position"));
    }
    let note = a.note.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(|n| clip(n, MAX_ANNOTATION_TEXT));
    let ts = now();
    conn.execute(
        "INSERT INTO bookmarks(book_id, kind, locator, highlight, note, color, chapter, percent, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9)",
        params![
            a.book_id,
            a.kind.as_str(),
            a.locator,
            clip(a.text.trim(), MAX_ANNOTATION_TEXT),
            note,
            a.color.as_deref().map(|c| clip(c, 32)),
            a.chapter.as_deref().map(|c| clip(c, 500)),
            a.percent.clamp(0.0, 1.0),
            ts
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// `note`: `Some("")` removes it, `None` keeps it. `color`: `None` keeps it.
pub fn update_annotation(conn: &Connection, id: i64, note: Option<&str>, color: Option<&str>) -> Result<()> {
    let n = conn.execute(
        "UPDATE bookmarks SET
           note = CASE WHEN ?2 THEN ?3 ELSE note END,
           color = COALESCE(?4, color),
           updated_at = ?5
         WHERE id = ?1",
        params![
            id,
            note.is_some(),
            note.map(str::trim).filter(|n| !n.is_empty()).map(|n| clip(n, MAX_ANNOTATION_TEXT)),
            color.map(|c| clip(c, 32)),
            now()
        ],
    )?;
    if n == 0 {
        return Err(crate::Error::NotFound(format!("annotation {id}")));
    }
    Ok(())
}

pub fn delete_annotation(conn: &Connection, id: i64) -> Result<()> {
    if conn.execute("DELETE FROM bookmarks WHERE id = ?1", [id])? == 0 {
        return Err(crate::Error::NotFound(format!("annotation {id}")));
    }
    Ok(())
}

/// All annotations of a book, in reading order.
pub fn book_annotations(conn: &Connection, book: BookId) -> Result<Vec<crate::Annotation>> {
    let mut stmt =
        conn.prepare_cached(&format!("SELECT {ANNOTATION_COLS} FROM bookmarks a WHERE a.book_id = ?1 ORDER BY a.percent, a.id"))?;
    let v = stmt.query_map([book], annotation_from_row)?.collect::<std::result::Result<_, _>>()?;
    Ok(v)
}

/// Annotations across the library, newest first, with their books.
pub fn list_annotations(conn: &Connection, q: &crate::AnnotationQuery) -> Result<Page<crate::AnnotationEntry>> {
    let mut wheres: Vec<&str> = Vec::new();
    let mut args: Vec<Box<dyn ToSql>> = Vec::new();
    if let Some(b) = q.book_id {
        wheres.push("a.book_id = ?");
        args.push(Box::new(b));
    }
    if let Some(k) = q.kind {
        wheres.push("a.kind = ?");
        args.push(Box::new(k.as_str()));
    }
    if let Some(c) = q.color.as_deref().filter(|c| !c.is_empty()) {
        wheres.push("a.color = ?");
        args.push(Box::new(c.to_owned()));
    }
    if let Some(t) = q.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        wheres.push("(a.highlight LIKE ? ESCAPE '\\' OR a.note LIKE ? ESCAPE '\\' OR b.title LIKE ? ESCAPE '\\')");
        let like = format!("%{}%", t.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        for _ in 0..3 {
            args.push(Box::new(like.clone()));
        }
    }
    let where_sql = if wheres.is_empty() { String::new() } else { format!(" WHERE {}", wheres.join(" AND ")) };
    let from = format!(" FROM bookmarks a JOIN books b ON b.id = a.book_id{where_sql}");
    let total: i64 = conn.query_row(&format!("SELECT COUNT(*){from}"), params_from_iter(args.iter()), |r| r.get(0))?;
    let limit = q.limit.clamp(1, 1000);
    let sql = format!(
        "SELECT {ANNOTATION_COLS}, b.title, b.authors, b.cover_key, b.format{from}
         ORDER BY a.created_at DESC, a.id DESC LIMIT {limit} OFFSET {}",
        q.offset
    );
    let mut stmt = conn.prepare(&sql)?;
    let items = stmt
        .query_map(params_from_iter(args.iter()), |r| {
            Ok(crate::AnnotationEntry {
                annotation: annotation_from_row(r)?,
                book_title: r.get(11)?,
                book_authors: split_list(r.get(12)?),
                cover_key: r.get(13)?,
                format: parse_format(r.get(14)?),
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(Page { items, total: total as u64, offset: q.offset })
}

/// (highlights, bookmarks) in the whole library.
pub fn annotation_counts(conn: &Connection) -> Result<(u64, u64)> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(kind = 'highlight'), 0), COALESCE(SUM(kind = 'bookmark'), 0) FROM bookmarks",
        [],
        |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
    )?)
}

pub fn book_shelves(conn: &Connection, book: BookId) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare_cached("SELECT shelf_id FROM shelf_books WHERE book_id = ?1")?;
    let ids = stmt.query_map([book], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    Ok(ids)
}

/// Subjects whose name holds `text` anywhere, those starting with it first.
pub fn list_tags(conn: &Connection, text: Option<&str>, offset: u32, limit: u32) -> Result<Page<crate::TagEntry>> {
    let pattern = anywhere(text);
    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tags t WHERE fold(t.name) LIKE ?1
           AND EXISTS (SELECT 1 FROM book_tags bt JOIN books b ON b.id = bt.book_id WHERE bt.tag_id = t.id AND b.missing = 0)",
        [&pattern],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare_cached(
        "SELECT t.id, t.name, COUNT(*) FROM tags t
           JOIN book_tags bt ON bt.tag_id = t.id JOIN books b ON b.id = bt.book_id AND b.missing = 0
         WHERE fold(t.name) LIKE ?1 GROUP BY t.id
         ORDER BY fold(t.name) LIKE substr(?1, 2) DESC, t.name COLLATE NOCASE LIMIT ?2 OFFSET ?3",
    )?;
    let items = stmt
        .query_map(params![pattern, limit.clamp(1, 1000), offset], |r| {
            Ok(crate::TagEntry { id: r.get(0)?, name: r.get(1)?, book_count: r.get::<_, i64>(2)? as u64 })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(Page { items, total: total as u64, offset })
}

/// Languages present in the library with their number of books, most common first.
pub fn list_languages(conn: &Connection) -> Result<Vec<(String, u64)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT lower(trim(language)) AS l, COUNT(*) AS n FROM books
         WHERE missing = 0 AND language IS NOT NULL AND trim(language) <> ''
         GROUP BY l ORDER BY n DESC, l",
    )?;
    let v = stmt.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64)))?.collect::<std::result::Result<_, _>>()?;
    Ok(v)
}

pub fn rename_shelf(conn: &Connection, id: i64, name: &str) -> Result<()> {
    let n = conn.execute("UPDATE shelves SET name = ?2 WHERE id = ?1", params![id, name.trim()])?;
    if n == 0 {
        return Err(crate::Error::NotFound(format!("collection {id}")));
    }
    Ok(())
}

/// Deletes a collection; its books stay in the library.
pub fn delete_shelf(conn: &Connection, id: i64) -> Result<()> {
    let n = conn.execute("DELETE FROM shelves WHERE id = ?1", [id])?;
    if n == 0 {
        return Err(crate::Error::NotFound(format!("collection {id}")));
    }
    Ok(())
}

pub fn create_shelf(conn: &Connection, name: &str) -> Result<i64> {
    conn.execute("INSERT INTO shelves(name, created_at) VALUES (?1, ?2)", params![name.trim(), now()])?;
    Ok(conn.last_insert_rowid())
}

pub fn add_to_shelf(conn: &Connection, shelf: i64, book: BookId) -> Result<()> {
    conn.execute("INSERT OR IGNORE INTO shelf_books(shelf_id, book_id, added_at) VALUES (?1,?2,?3)", params![shelf, book, now()])?;
    Ok(())
}

/// Adds several books to a collection at once. Returns how many were new in it.
pub fn add_many_to_shelf(conn: &mut Connection, shelf: i64, books: &[BookId]) -> Result<usize> {
    let tx = conn.transaction()?;
    let mut added = 0;
    {
        let at = now();
        let mut stmt = tx.prepare_cached("INSERT OR IGNORE INTO shelf_books(shelf_id, book_id, added_at) VALUES (?1,?2,?3)")?;
        for book in books {
            added += stmt.execute(params![shelf, book, at])?;
        }
    }
    tx.commit()?;
    Ok(added)
}

/// Marks several books as favourites, or not. Returns how many changed.
pub fn set_many_favorite(conn: &mut Connection, books: &[BookId], fav: bool) -> Result<usize> {
    let tx = conn.transaction()?;
    let mut changed = 0;
    {
        let mut stmt = tx.prepare_cached("UPDATE books SET favorite=?2 WHERE id=?1 AND favorite<>?2")?;
        for book in books {
            changed += stmt.execute(params![book, fav])?;
        }
    }
    tx.commit()?;
    Ok(changed)
}

/// Marks several books as finished, keeping where each was left and the day
/// of those finished before; or as not read, which forgets both. Returns how
/// many changed. Highlights and notes are never touched.
pub fn set_many_finished(conn: &mut Connection, books: &[BookId], finished: bool) -> Result<usize> {
    let tx = conn.transaction()?;
    let mut changed = 0;
    {
        let at = now();
        if finished {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO progress(book_id, locator, percent, finished, updated_at, finished_at) VALUES (?1,'',1,1,?2,?2)
                 ON CONFLICT(book_id) DO UPDATE SET percent=1, finished=1, updated_at=excluded.updated_at, finished_at=excluded.finished_at
                 WHERE NOT progress.finished",
            )?;
            for book in books {
                changed += stmt.execute(params![book, at])?;
            }
        } else {
            let mut stmt = tx.prepare_cached("DELETE FROM progress WHERE book_id=?1")?;
            for book in books {
                changed += stmt.execute([book])?;
            }
        }
    }
    tx.commit()?;
    Ok(changed)
}

/// Removes several books from a collection at once. Returns how many were in it.
pub fn remove_many_from_shelf(conn: &mut Connection, shelf: i64, books: &[BookId]) -> Result<usize> {
    let tx = conn.transaction()?;
    let mut removed = 0;
    {
        let mut stmt = tx.prepare_cached("DELETE FROM shelf_books WHERE shelf_id=?1 AND book_id=?2")?;
        for book in books {
            removed += stmt.execute(params![shelf, book])?;
        }
    }
    tx.commit()?;
    Ok(removed)
}

pub fn remove_from_shelf(conn: &Connection, shelf: i64, book: BookId) -> Result<()> {
    conn.execute("DELETE FROM shelf_books WHERE shelf_id=?1 AND book_id=?2", params![shelf, book])?;
    Ok(())
}

pub fn list_shelves(conn: &Connection) -> Result<Vec<Shelf>> {
    let mut stmt = conn.prepare_cached(
        "SELECT s.id, s.name, (SELECT COUNT(*) FROM shelf_books sb WHERE sb.shelf_id = s.id) FROM shelves s ORDER BY s.name",
    )?;
    let v = stmt
        .query_map([], |r| Ok(Shelf { id: r.get(0)?, name: r.get(1)?, book_count: r.get::<_, i64>(2)? as u64 }))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(v)
}

pub fn set_favorite(conn: &Connection, id: BookId, fav: bool) -> Result<()> {
    conn.execute("UPDATE books SET favorite=?2 WHERE id=?1", params![id, fav])?;
    Ok(())
}

pub fn set_rating(conn: &Connection, id: BookId, rating: Option<u8>) -> Result<()> {
    conn.execute("UPDATE books SET rating=?2 WHERE id=?1", params![id, rating.map(|r| r.min(5))])?;
    Ok(())
}

pub fn set_cover_key(conn: &Connection, id: BookId, key: &str) -> Result<()> {
    conn.execute("UPDATE books SET cover_key=?2 WHERE id=?1", params![id, key])?;
    Ok(())
}

/// A cover chosen by the user: kept by rescans, like edited metadata.
/// Returns the previous key when no other book still uses it.
pub fn set_user_cover_key(conn: &mut Connection, id: BookId, key: &str) -> Result<Option<String>> {
    let tx = conn.transaction()?;
    let old: Option<String> = tx
        .query_row("SELECT cover_key FROM books WHERE id=?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| crate::Error::NotFound(format!("book {id}")))?;
    tx.execute("UPDATE books SET cover_key=?2, user_edited=1, updated_at=?3 WHERE id=?1", params![id, key, now()])?;
    let orphan = match old {
        Some(old) if old != key => {
            let used: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM books WHERE cover_key=?1)", [&old], |r| r.get(0))?;
            (!used).then_some(old)
        }
        _ => None,
    };
    tx.commit()?;
    Ok(orphan)
}

pub fn stats(conn: &Connection) -> Result<LibraryStats> {
    let mut s = conn.query_row(
        "SELECT COUNT(*) FILTER (WHERE missing=0), COUNT(*) FILTER (WHERE missing=1),
                COUNT(cover_key) FILTER (WHERE missing=0), COALESCE(SUM(size) FILTER (WHERE missing=0), 0),
                COUNT(DISTINCT series COLLATE NOCASE)
         FROM books",
        [],
        |r| {
            Ok(LibraryStats {
                books: r.get::<_, i64>(0)? as u64,
                missing: r.get::<_, i64>(1)? as u64,
                with_cover: r.get::<_, i64>(2)? as u64,
                total_bytes: r.get::<_, i64>(3)? as u64,
                series: r.get::<_, i64>(4)? as u64,
                ..Default::default()
            })
        },
    )?;
    s.authors = conn.query_row("SELECT COUNT(*) FROM authors", [], |r| r.get::<_, i64>(0))? as u64;
    let mut stmt = conn.prepare("SELECT format, COUNT(*) FROM books WHERE missing=0 GROUP BY format ORDER BY 2 DESC")?;
    s.by_format = stmt
        .query_map([], |r| Ok((parse_format(r.get(0)?), r.get::<_, i64>(1)? as u64)))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_letter_searches_titles_authors_and_series_only() {
        assert_eq!(fts_query("a").unwrap(), "{title authors series} : (\"a\"*)");
        assert_eq!(fts_query("el").unwrap(), "\"el\"*");
        assert_eq!(fts_query("rueda del t").unwrap(), "\"rueda\"* AND \"del\"* AND \"t\"*");
        assert!(fts_query(" - ").is_none());
    }

    #[test]
    fn names_are_found_however_they_are_typed() {
        let conn = Connection::open_in_memory().unwrap();
        configure(&conn).unwrap();
        let hit = |name: &str, typed: &str| -> bool {
            conn.query_row("SELECT fold(?1) LIKE ?2", params![name, anywhere(Some(typed))], |r| r.get(0)).unwrap()
        };
        assert!(hit("Julio Cortázar", "cortazar"));
        assert!(hit("ÉMILE ZOLA", "émile"));
        assert!(hit("Ursula K. Le Guin", "guin"));
        assert!(!hit("Ursula K. Le Guin", "gwin"));
        assert!(hit("100% Pure", "100%"));
    }
}
