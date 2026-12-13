//! Free books and audiobooks to add to the library: Project Gutenberg and
//! LibriVox. Each source is off until the user turns it on, and is asked only
//! for what they search, open or download. Nothing here logs in anywhere.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use biblion_core::BookId;
use serde::{Deserialize, Serialize};

use crate::online::NetError;
use crate::{gutenberg, librivox};

/// No single file of a book comes near this.
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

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
    pub fn search(&self, source: Source, text: &str, lang: &str, page: u32) -> Result<FreePage, NetError> {
        let words = words(text);
        match source {
            Source::Gutenberg => self.gutenberg.search(&words, lang, page),
            Source::Librivox => self.librivox.search(&words, lang, page),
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

    /// Downloads a book to `target`. It is gathered under a hidden name, which
    /// the library ignores, and appears whole or not at all.
    pub fn download(&self, source: Source, book: &FreeDetails, target: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
        let http = match source {
            Source::Gutenberg => &self.gutenberg.http,
            Source::Librivox => &self.librivox.http,
        };
        // Best effort: a book without its cover is still a book.
        let cover = || self.cover(source, &book.id).ok();
        store(source, book, target, cancel, progress, &|url| http.open(url), &cover)
    }
}

type Body = Box<dyn Read>;

fn store(
    source: Source,
    book: &FreeDetails,
    target: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
    open: &dyn Fn(&str) -> Result<Body, NetError>,
    cover: &dyn Fn() -> Option<Vec<u8>>,
) -> Result<(), FreeError> {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let tmp = target.with_file_name(format!(".{name}.part"));
    let clean = || {
        let _ = if tmp.is_dir() { fs::remove_dir_all(&tmp) } else { fs::remove_file(&tmp) };
    };
    clean();
    let run = || -> Result<(), FreeError> {
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut done = 0;
        if source == Source::Gutenberg {
            let part = book.files.first().ok_or(NetError::Http(gutenberg::NAME, 404))?;
            fetch(open(&part.url)?, &tmp, b"PK", gutenberg::NAME, cancel, &mut done, progress)?;
        } else {
            fs::create_dir(&tmp)?;
            for (i, part) in book.files.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return Err(FreeError::Cancelled);
                }
                let file = tmp.join(format!("{:03} {}", i + 1, file_name(&part.name)));
                fetch(open(&part.url)?, &file, b"", librivox::NAME, cancel, &mut done, progress)?;
            }
            if let Some(bytes) = cover() {
                fs::write(tmp.join("cover.jpg"), bytes)?;
            }
        }
        if target.exists() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} already exists", target.display())).into());
        }
        Ok(fs::rename(&tmp, target)?)
    };
    let result = run();
    if result.is_err() {
        clean();
    }
    result
}

/// Copies one answer to a file, checking it is not a web page in disguise.
pub fn fetch(mut body: Body, path: &Path, magic: &[u8], source: &'static str, cancel: &AtomicBool, done: &mut u64, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
    let mut out = fs::File::create(path)?;
    let mut buf = vec![0; 64 * 1024];
    let mut size = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(FreeError::Cancelled);
        }
        let n = match body.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(NetError::Offline(source, e.to_string()).into()),
        };
        if size == 0 && (n == 0 || !buf[..n].starts_with(magic) || buf[0] == b'<') {
            return Err(NetError::Invalid(source, "this is not the file".into()).into());
        }
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > MAX_FILE_BYTES {
            return Err(NetError::Invalid(source, "the file is too large".into()).into());
        }
        out.write_all(&buf[..n])?;
        *done += n as u64;
        progress(*done);
    }
    Ok(out.sync_all()?)
}

/// The place of a book inside a library folder: always the same for the same
/// book, so it can be told when it is already there.
pub fn target(source: Source, root: &Path, book: &FreeDetails) -> PathBuf {
    let short = |s: &str, max| file_name(&s.chars().take(max).collect::<String>());
    let by = book.authors.first().map(|a| format!(" - {}", short(a, 50))).unwrap_or_default();
    let name = format!("{}{by}", short(&book.title, 90));
    match source {
        Source::Gutenberg => root.join("Project Gutenberg").join(format!("{name} ({}).epub", book.id)),
        Source::Librivox => root.join("LibriVox").join(format!("{name} ({})", book.id)),
    }
}

/// A name that is valid on every system and cannot point anywhere else.
fn file_name(s: &str) -> String {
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
    use std::cell::Cell;

    fn book(source: Source) -> FreeDetails {
        let part = |n: &str| Part { url: n.into(), name: n.into(), size: 4 };
        let files = if source == Source::Gutenberg { vec![part("a")] } else { vec![part("a.mp3"), part("../b.mp3")] };
        FreeDetails { id: "84".into(), title: "What? A/B: \"tale\"...".into(), authors: vec!["Ana Paz".into()], files, ..Default::default() }
    }

    #[test]
    fn names_are_safe_and_stable() {
        let root = Path::new("/books");
        assert_eq!(target(Source::Gutenberg, root, &book(Source::Gutenberg)), root.join("Project Gutenberg/What A B tale - Ana Paz (84).epub"));
        assert_eq!(target(Source::Librivox, root, &book(Source::Librivox)), root.join("LibriVox/What A B tale - Ana Paz (84)"));
        assert_eq!(file_name("../.."), "Untitled");
        assert_eq!(words("Galdós: l.es OR \"Miau\""), ["galdós", "l", "es", "or", "miau"]);
    }

    #[test]
    fn a_download_appears_whole_or_not_at_all() {
        let tmp = tempfile::tempdir().unwrap();
        let go = AtomicBool::new(false);
        let run = |source, data: &'static [u8], cancel: &AtomicBool| {
            let (b, seen) = (book(source), Cell::new(0));
            let path = target(source, tmp.path(), &b);
            let r = store(source, &b, &path, cancel, &|n| seen.set(n), &|_| Ok(Box::new(data)), &|| Some(b"img".to_vec()));
            (r, path, seen.get())
        };
        let left = |path: &Path| fs::read_dir(path.parent().unwrap()).unwrap().count();

        // An error page instead of the book, then a cancelled download.
        let (r, path, _) = run(Source::Gutenberg, b"<html>", &go);
        assert!(matches!(r, Err(FreeError::Net(_))) && left(&path) == 0);
        let (r, path, _) = run(Source::Librivox, b"ID3.", &AtomicBool::new(true));
        assert!(matches!(r, Err(FreeError::Cancelled)) && left(&path) == 0);

        let (r, path, done) = run(Source::Gutenberg, b"PK..", &go);
        assert!(r.is_ok() && done == 4 && fs::read(&path).unwrap() == b"PK..");
        // Never over what is already there.
        assert!(matches!(run(Source::Gutenberg, b"PK!!", &go).0, Err(FreeError::Io(_))));
        assert_eq!((fs::read(&path).unwrap().as_slice(), left(&path)), (&b"PK.."[..], 1));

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
            let page = free.search(source, text, "es", 0).unwrap();
            println!("{page:#?}");
            let popular = free.search(source, "", "", 1).unwrap();
            println!("popular, page 2: {} more={} {:?}", popular.items.len(), popular.more, popular.items.first());
            assert!(popular.more && popular.items.len() > 10);
            assert!(free.search(source, "zzzqqqxxy", "", 0).unwrap().items.is_empty());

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
