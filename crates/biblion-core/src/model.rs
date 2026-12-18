use serde::{Deserialize, Serialize};

pub type BookId = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Epub,
    Pdf,
    Cbz,
    Cbr,
    Mobi,
    Azw3,
    /// FictionBook, alone or in a zip.
    Fb2,
    Txt,
    Docx,
    Odt,
    Rtf,
    /// Scanned pages.
    Djvu,
    Cb7,
    Cbt,
    /// An audiobook: one `.m4b`, or a folder of audio files.
    Audio,
}

impl Format {
    pub const ALL: [Format; 15] = [
        Format::Epub,
        Format::Pdf,
        Format::Cbz,
        Format::Cbr,
        Format::Mobi,
        Format::Azw3,
        Format::Fb2,
        Format::Txt,
        Format::Docx,
        Format::Odt,
        Format::Rtf,
        Format::Djvu,
        Format::Cb7,
        Format::Cbt,
        Format::Audio,
    ];

    /// The format of a book file. Audio is never recognised by extension:
    /// an `.mp3` is only a book inside an audiobook folder (`formats::audio`).
    pub fn from_extension(ext: &str) -> Option<Self> {
        Some(match ext.to_ascii_lowercase().as_str() {
            "epub" => Format::Epub,
            "pdf" => Format::Pdf,
            "cbz" => Format::Cbz,
            "cbr" => Format::Cbr,
            "mobi" | "prc" => Format::Mobi,
            "azw3" | "azw" | "kf8" => Format::Azw3,
            "fb2" | "fbz" => Format::Fb2,
            "txt" => Format::Txt,
            "docx" => Format::Docx,
            "odt" => Format::Odt,
            "rtf" => Format::Rtf,
            "djvu" | "djv" => Format::Djvu,
            "cb7" => Format::Cb7,
            "cbt" => Format::Cbt,
            _ => return None,
        })
    }

    pub fn from_path(path: &std::path::Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?;
        // "~$Book.docx" is Word's lock file, not a book.
        if name.starts_with("~$") {
            return None;
        }
        if name.len() > 8 && name.to_ascii_lowercase().ends_with(".fb2.zip") {
            return Some(Format::Fb2);
        }
        path.extension().and_then(|e| e.to_str()).and_then(Self::from_extension)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Format::Epub => "epub",
            Format::Pdf => "pdf",
            Format::Cbz => "cbz",
            Format::Cbr => "cbr",
            Format::Mobi => "mobi",
            Format::Azw3 => "azw3",
            Format::Fb2 => "fb2",
            Format::Txt => "txt",
            Format::Docx => "docx",
            Format::Odt => "odt",
            Format::Rtf => "rtf",
            Format::Djvu => "djvu",
            Format::Cb7 => "cb7",
            Format::Cbt => "cbt",
            Format::Audio => "audio",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        if s == "audio" { Some(Format::Audio) } else { Self::from_extension(s) }
    }

    pub fn is_comic(self) -> bool {
        matches!(self, Format::Cbz | Format::Cbr | Format::Cb7 | Format::Cbt)
    }

    /// Text documents, shown as a book made when they are opened.
    pub fn is_document(self) -> bool {
        matches!(self, Format::Txt | Format::Docx | Format::Odt | Format::Rtf)
    }
}

/// Someone who worked on a book other than its authors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contributor {
    pub name: String,
    /// MARC relator code: `trl` translator, `ill` illustrator, `edt` editor,
    /// `nrt` narrator, `ctb` contributor (when unknown)…
    pub role: String,
}

/// A book identifier with its scheme (`isbn`, `uuid`, `asin`, `doi`…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identifier {
    pub scheme: String,
    pub value: String,
}

/// Metadata extracted from a file (before it is stored in the DB).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Metadata {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub series: Option<String>,
    pub series_index: Option<f64>,
    pub publisher: Option<String>,
    pub language: Option<String>,
    pub isbn: Option<String>,
    pub published: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub page_count: Option<u32>,
    pub subtitle: Option<String>,
    pub contributors: Vec<Contributor>,
    pub identifiers: Vec<Identifier>,
    pub rights: Option<String>,
    pub source: Option<String>,
    /// Last modification of the edition, as written in the file.
    pub modified: Option<String>,
    /// e.g. "EPUB 3.0", "PDF 1.7", "MOBI 6".
    pub format_version: Option<String>,
}

/// A change for many books at once. What is None (or empty) stays as each
/// book has it; an empty text clears it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BulkEdit {
    pub authors: Option<Vec<String>>,
    pub series: Option<String>,
    /// Numbers the books in their series from here, in the order given.
    pub number_from: Option<f64>,
    pub language: Option<String>,
    pub publisher: Option<String>,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
}

/// What the player needs to know about an audiobook.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioBook {
    /// How many files it is made of (see `Library::audio_file`).
    pub files: usize,
    pub chapters: Vec<AudioChapter>,
    pub seconds: f64,
}

/// A chapter: a stretch of one of the files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioChapter {
    pub title: String,
    pub file: usize,
    /// Seconds into that file.
    pub start: f64,
    pub seconds: f64,
}

/// Numbers generated by analysing a book's content (see `Library::analyze`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookStats {
    pub words: u64,
    /// Non-whitespace characters of the text.
    pub characters: u64,
    /// Entries in the table of contents (or sections when there is none).
    pub chapters: u32,
    pub images: u32,
    /// Estimate at 250 words per minute.
    pub reading_minutes: u32,
}

impl BookStats {
    pub const WORDS_PER_MINUTE: u64 = 250;

    pub fn new(words: u64, characters: u64, chapters: u32, images: u32) -> Self {
        let reading_minutes = words.div_ceil(Self::WORDS_PER_MINUTE) as u32;
        Self { words, characters, chapters, images, reading_minutes }
    }
}

/// What an annotation marks: a passage (with optional note) or a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationKind {
    Highlight,
    Bookmark,
}

impl AnnotationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AnnotationKind::Highlight => "highlight",
            AnnotationKind::Bookmark => "bookmark",
        }
    }
}

/// A highlight (quote, with an optional note) or a bookmark in a book.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Annotation {
    pub id: i64,
    pub book_id: BookId,
    pub kind: AnnotationKind,
    /// Opaque position for the reader (an EPUB CFI or CFI range).
    pub locator: String,
    /// The highlighted passage, or the first words of a bookmarked page.
    pub text: String,
    pub note: Option<String>,
    pub color: Option<String>,
    pub chapter: Option<String>,
    /// Position in the book, 0.0 – 1.0 (orders annotations in reading order).
    pub percent: f64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAnnotation {
    pub book_id: BookId,
    pub kind: AnnotationKind,
    pub locator: String,
    pub text: String,
    pub note: Option<String>,
    pub color: Option<String>,
    pub chapter: Option<String>,
    pub percent: f64,
}

/// Library-wide annotation listing (the Notes screen).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AnnotationQuery {
    pub book_id: Option<BookId>,
    pub kind: Option<AnnotationKind>,
    pub color: Option<String>,
    /// Matches the passage or the note.
    pub text: Option<String>,
    pub offset: u32,
    pub limit: u32,
}

/// An annotation with what the UI needs to show its book.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationEntry {
    pub annotation: Annotation,
    pub book_title: String,
    pub book_authors: Vec<String>,
    pub cover_key: Option<String>,
    pub format: Format,
}

/// A book as the UI sees it in listings (lightweight).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookSummary {
    pub id: BookId,
    pub title: String,
    pub authors: Vec<String>,
    pub series: Option<String>,
    pub series_index: Option<f64>,
    pub format: Format,
    pub has_cover: bool,
    /// Thumbnail key in the cover cache.
    pub cover_key: Option<String>,
    pub progress: Option<f64>,
    pub favorite: bool,
}

/// Full record of a book.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: BookId,
    pub path: String,
    pub format: Format,
    pub size: u64,
    pub fingerprint: String,
    pub metadata: Metadata,
    pub has_cover: bool,
    pub cover_key: Option<String>,
    pub added_at: i64,
    pub updated_at: i64,
    pub missing: bool,
    pub favorite: bool,
    pub rating: Option<u8>,
    pub progress: Option<ReadingProgress>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReadingProgress {
    /// Opaque position for the reader (EPUB CFI, page number for PDF/comics…).
    pub locator: String,
    /// 0.0 – 1.0
    pub percent: f64,
    pub updated_at: i64,
    pub finished: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    #[default]
    Title,
    Author,
    Series,
    AddedDesc,
    RecentlyRead,
    Relevance,
}

/// The two halves of a library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Media {
    Books,
    Audiobooks,
}

/// Listing query: combinable filters + pagination.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BookQuery {
    /// Free text (FTS5): title, authors, series, tags, description.
    pub text: Option<String>,
    pub author_id: Option<i64>,
    pub series: Option<String>,
    pub tag: Option<String>,
    pub shelf_id: Option<i64>,
    pub format: Option<Format>,
    /// Only books to read, or only audiobooks.
    pub media: Option<Media>,
    pub favorites_only: bool,
    pub reading_only: bool,
    /// Only books marked as finished.
    pub finished_only: bool,
    /// Language code as stored ("es", "en-GB"…), compared ignoring case.
    pub language: Option<String>,
    pub include_missing: bool,
    pub sort: SortBy,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u64,
    pub offset: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorEntry {
    pub id: i64,
    pub name: String,
    pub book_count: u64,
}

/// A subject (EPUB `dc:subject`, comic genre…) and how many books have it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagEntry {
    pub id: i64,
    pub name: String,
    pub book_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shelf {
    pub id: i64,
    pub name: String,
    pub book_count: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryStats {
    pub books: u64,
    pub missing: u64,
    pub authors: u64,
    pub series: u64,
    pub with_cover: u64,
    pub total_bytes: u64,
    pub by_format: Vec<(Format, u64)>,
}
