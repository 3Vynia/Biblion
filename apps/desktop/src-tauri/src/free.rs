//! Free books and audiobooks to add to the library: Project Gutenberg and
//! LibriVox. Each source is off until the user turns it on, and is asked only
//! for what they search, open or download. Nothing here logs in anywhere.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use biblion_core::BookId;
use serde::{Deserialize, Serialize};

use crate::downloads::{fetch, len, Open, Want};
use crate::online::NetError;
use crate::{gutenberg, librivox};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Gutenberg,
    Librivox,
}

/// Languages to search in: ISO 639-1, ISO 639-2 and the English name, since
/// each source writes them in its own way.
const LANGUAGES: [(&str, &str, &str); 12] = [
    ("en", "eng", "English"),
    ("es", "spa", "Spanish"),
    ("fr", "fra", "French"),
    ("de", "deu", "German"),
    ("it", "ita", "Italian"),
    ("pt", "por", "Portuguese"),
    ("nl", "nld", "Dutch"),
    ("fi", "fin", "Finnish"),
    ("ru", "rus", "Russian"),
    ("zh", "zho", "Chinese"),
    ("la", "lat", "Latin"),
    ("ca", "cat", "Catalan"),
];

pub fn language(code: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    LANGUAGES.iter().find(|l| l.0 == code)
}

/// Kinds of books to look through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    Adventure,
    Mystery,
    Horror,
    Scifi,
    Fantasy,
    Romance,
    Humor,
    Stories,
    Children,
    Poetry,
    Drama,
    History,
    Philosophy,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Popular,
    Newest,
    Title,
}

/// What the user is looking for; everything empty is the most popular.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Search {
    pub text: String,
    pub language: String,
    pub topic: Option<Topic>,
    pub sort: Sort,
    pub page: u32,
}

pub fn is_language(name: &str) -> bool {
    LANGUAGES.iter().any(|l| l.2 == name)
}

/// One search result.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FreeBook {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub language: Option<String>,
    /// Seconds, for audiobooks.
    pub duration: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FreePage {
    pub items: Vec<FreeBook>,
    pub more: bool,
}

/// A file to download.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub url: String,
    pub name: String,
    pub size: u64,
}

/// Everything about one book, with what its download is made of.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FreeDetails {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub description: Option<String>,
    pub languages: Vec<String>,
    pub subjects: Vec<String>,
    /// What the source says about its copyright.
    pub rights: Option<String>,
    pub url: String,
    /// Bytes to download.
    pub size: u64,
    /// Chapters, for audiobooks; 0 when there is nothing Biblion can open.
    pub parts: usize,
    /// Where it goes, when there is a folder for it.
    pub path: Option<PathBuf>,
    /// The book, when it is already in the library.
    pub owned: Option<BookId>,
    #[serde(skip)]
    pub files: Vec<Part>,
}

#[derive(Debug)]
pub enum FreeError {
    Net(NetError),
    Io(io::Error),
    Cancelled,
}

impl From<NetError> for FreeError {
    fn from(e: NetError) -> Self {
        FreeError::Net(e)
    }
}

impl From<io::Error> for FreeError {
    fn from(e: io::Error) -> Self {
        FreeError::Io(e)
    }
}

pub struct FreeSources {
    gutenberg: gutenberg::Client,
    librivox: librivox::Client,
}

impl Default for FreeSources {
    fn default() -> Self {
        Self { gutenberg: gutenberg::Client::new(), librivox: librivox::Client::new() }
    }
}

impl FreeSources {
    /// Matches for the words, or the most popular books when there are none.
    pub fn search(&self, source: Source, search: &Search) -> Result<FreePage, NetError> {
        let words = words(&search.text);
        match source {
            Source::Gutenberg => self.gutenberg.search(&words, search),
            Source::Librivox => self.librivox.search(&words, search),
        }
    }

    pub fn details(&self, source: Source, id: &str) -> Result<FreeDetails, NetError> {
        match source {
            Source::Gutenberg => self.gutenberg.details(id),
            Source::Librivox => self.librivox.details(id),
        }
    }

    pub fn cover(&self, source: Source, id: &str) -> Result<Vec<u8>, NetError> {
        match source {
            Source::Gutenberg => self.gutenberg.cover(id),
            Source::Librivox => self.librivox.cover(id),
        }
    }

    /// Downloads a book to `target`. It is gathered in a hidden folder, which
    /// the library ignores, and appears whole or not at all.
    pub fn download(&self, source: Source, book: &FreeDetails, target: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
        let http = match source {
            Source::Gutenberg => &self.gutenberg.http,
            Source::Librivox => &self.librivox.http,
        };
        // Best effort: a book without its cover is still a book.
        let cover = || self.cover(source, &book.id).ok();
        store(source, book, target, cancel, progress, &|ask| http.open(ask), &cover)
    }
}

/// Where a book is gathered, next to its place.
pub fn gathering(target: &Path) -> PathBuf {
    target.with_file_name(format!(".{}.part", target.file_name().unwrap_or_default().to_string_lossy()))
}

fn store(source: Source, book: &FreeDetails, target: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64), open: Open, cover: &dyn Fn() -> Option<Vec<u8>>) -> Result<(), FreeError> {
    // Never over what is already there.
    if target.exists() {
        return Ok(());
    }
    let tmp = gathering(target);
    if tmp.is_file() {
        fs::remove_file(&tmp)?; // left by an older version
    }
    fs::create_dir_all(&tmp)?;
    if source == Source::Gutenberg {
        let part = book.files.first().ok_or(NetError::Http(gutenberg::NAME, 404))?;
        let file = tmp.join("book.epub");
        fetch(open, &Want { source: gutenberg::NAME, url: &part.url, magic: b"PK", checked: false }, &file, cancel, progress)?;
        fs::rename(&file, target)?;
        let _ = fs::remove_dir_all(&tmp);
        return Ok(());
    }
    let mut before = 0;
    for (i, part) in book.files.iter().enumerate() {
        let file = tmp.join(format!("{:03} {}", i + 1, file_name(&part.name)));
        fetch(open, &Want { source: librivox::NAME, url: &part.url, magic: b"", checked: false }, &file, cancel, &|n| progress(before + n))?;
        before += len(&file);
    }
    if let Some(bytes) = cover() {
        fs::write(tmp.join("cover.jpg"), bytes)?;
    }
    Ok(fs::rename(&tmp, target)?)
}

/// The place of a book in its service's folder, by author: always the same
/// for the same book, so it can be told when it is already there.
pub fn target(source: Source, folder: &Path, book: &FreeDetails) -> PathBuf {
    let short = |s: &str, max| file_name(&s.chars().take(max).collect::<String>());
    let dir = match book.authors.first() {
        Some(a) => folder.join(short(a, 60)),
        None => folder.to_path_buf(),
    };
    let name = format!("{} ({})", short(&book.title, 90), book.id);
    match source {
        Source::Gutenberg => dir.join(format!("{name}.epub")),
        Source::Librivox => dir.join(name),
    }
}

/// Where Biblion 0.2 put the same book, all in one folder.
fn earlier(source: Source, folder: &Path, book: &FreeDetails) -> PathBuf {
    let short = |s: &str, max| file_name(&s.chars().take(max).collect::<String>());
    let by = book.authors.first().map(|a| format!(" - {}", short(a, 50))).unwrap_or_default();
    let name = format!("{}{by} ({})", short(&book.title, 90), book.id);
    match source {
        Source::Gutenberg => folder.join(format!("{name}.epub")),
        Source::Librivox => folder.join(name),
    }
}

/// The book's place: where an earlier version saved it, if it is there, so
/// nothing is downloaded twice or moved.
pub fn place(source: Source, folder: &Path, book: &FreeDetails) -> PathBuf {
    let old = earlier(source, folder, book);
    if old.exists() { old } else { target(source, folder, book) }
}

/// A name that is valid on every system and cannot point anywhere else.
pub fn file_name(s: &str) -> String {
    let clean: String = s.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(|c: char| c == '.' || c == ' ');
    if clean.is_empty() { "Untitled".into() } else { clean.into() }
}

/// Plain lowercase words: the sources give a meaning to signs and to AND, OR.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(12).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::tests::server;
    use std::cell::{Cell, RefCell};

    fn book(source: Source) -> FreeDetails {
        let part = |n: &str| Part { url: n.into(), name: n.into(), size: 4 };
        let files = if source == Source::Gutenberg { vec![part("a")] } else { vec![part("a.mp3"), part("../b.mp3")] };
        FreeDetails { id: "84".into(), title: "What? A/B: \"tale\"...".into(), authors: vec!["Ana Paz".into()], files, ..Default::default() }
    }

    #[test]
    fn names_are_safe_and_stable() {
        let root = Path::new("/books/Project Gutenberg");
        assert_eq!(target(Source::Gutenberg, root, &book(Source::Gutenberg)), root.join("Ana Paz/What A B tale (84).epub"));
        assert_eq!(target(Source::Librivox, root, &book(Source::Librivox)), root.join("Ana Paz/What A B tale (84)"));
        let nobody = FreeDetails { authors: vec![], ..book(Source::Gutenberg) };
        assert_eq!(target(Source::Gutenberg, root, &nobody), root.join("What A B tale (84).epub"));
        assert_eq!(earlier(Source::Gutenberg, root, &book(Source::Gutenberg)), root.join("What A B tale - Ana Paz (84).epub"));
        assert_eq!(file_name("../.."), "Untitled");
        assert_eq!(words("Galdós: l.es OR \"Miau\""), ["galdós", "l", "es", "or", "miau"]);
    }

    #[test]
    fn a_download_appears_whole_or_not_at_all() {
        let tmp = tempfile::tempdir().unwrap();
        let go = AtomicBool::new(false);
        let log = RefCell::default();
        let run = |source, data: &'static [u8], cancel: &AtomicBool| {
            let (b, seen) = (book(source), Cell::new(0));
            let path = target(source, tmp.path(), &b);
            let r = store(source, &b, &path, cancel, &|n| seen.set(n), &server(data, 2, Some("v1"), &log), &|| Some(b"img".to_vec()));
            (r, path, seen.get())
        };

        // An error page instead of the book, then a stopped download.
        let (r, path, _) = run(Source::Gutenberg, b"<html>", &go);
        assert!(matches!(r, Err(FreeError::Net(_))) && !path.exists());
        let (r, path, _) = run(Source::Librivox, b"ID3.", &AtomicBool::new(true));
        assert!(matches!(r, Err(FreeError::Cancelled)) && !path.exists() && gathering(&path).is_dir());

        let (r, path, done) = run(Source::Gutenberg, b"PK..", &go);
        assert!(r.is_ok() && done == 4 && fs::read(&path).unwrap() == b"PK..");
        // Never over what is already there.
        assert!(run(Source::Gutenberg, b"PK!!", &go).0.is_ok());
        assert_eq!((fs::read(&path).unwrap().as_slice(), gathering(&path).exists()), (&b"PK.."[..], false));

        let (r, path, done) = run(Source::Librivox, b"ID3.", &go);
        assert!(r.is_ok() && done == 8);
        let mut names: Vec<_> = fs::read_dir(&path).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["001 a.mp3", "002 b.mp3", "cover.jpg"]);
    }

    /// Asks the real sites: `cargo test live_free -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_free_sources() {
        let (free, tmp, go) = (FreeSources::default(), tempfile::tempdir().unwrap(), AtomicBool::new(false));
        let lib = biblion_core::Library::open(&tmp.path().join("data")).unwrap();
        for (source, text) in [(Source::Gutenberg, "Galdós marianela"), (Source::Librivox, "Galdós theros")] {
            let page = free.search(source, &Search { text: text.into(), language: "es".into(), ..Default::default() }).unwrap();
            println!("{page:#?}");
            let popular = free.search(source, &Search { page: 1, ..Default::default() }).unwrap();
            println!("popular, page 2: {} more={} {:?}", popular.items.len(), popular.more, popular.items.first());
            assert!(popular.more && popular.items.len() > 10);
            assert!(free.search(source, &Search { text: "zzzqqqxxy".into(), ..Default::default() }).unwrap().items.is_empty());

            let book = free.details(source, &page.items[0].id).unwrap();
            println!("{book:#?}\ncover: {}", free.cover(source, &book.id).unwrap().len());
            let root = tmp.path().join("books");
            let path = target(source, &root, &book);
            let seen = Cell::new(0);
            free.download(source, &book, &path, &go, &|n| seen.set(n)).unwrap();
            println!("{} of {} bytes in {}", seen.get(), book.size, path.display());

            let folder = vec![path.parent().unwrap().to_path_buf()];
            let mut opts = biblion_core::scanner::ScanOptions { light: true, ..Default::default() };
            if source == Source::Gutenberg { opts.roots = folder } else { opts.audio_roots = folder }
            lib.scan(&opts, &|_| {}).unwrap();
            let id = lib.book_at(&path).unwrap().expect("in the library");
            let b = lib.get_book(id).unwrap();
            println!("{:?} {:?} {:?} cover {:?}", b.format, b.metadata.title, b.metadata.authors, b.cover_key);
        }
    }
}
