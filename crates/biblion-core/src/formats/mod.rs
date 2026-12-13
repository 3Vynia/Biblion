//! Per-format metadata and cover extraction.
//!
//! Every function is independent of the DB: it takes a path and returns
//! [`Extracted`]. They run in parallel from the scanner.

pub mod audio;
pub mod comic;
pub mod comic_write;
pub mod djvu;
pub mod document;
pub mod epub;
pub mod fb2;
pub mod mobi;
pub mod office;
pub mod pdf;
pub mod rtf;
pub mod txt;
pub mod util;

use std::path::Path;

use crate::{Error, Format, Metadata, Result};

/// Read limit for a cover image (protection against zip bombs).
pub const MAX_COVER_BYTES: u64 = 32 * 1024 * 1024;
/// Limit for metadata text files (OPF, ComicInfo.xml…).
pub const MAX_META_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct Extracted {
    pub metadata: Metadata,
    /// Raw bytes of the cover image, if one was found.
    pub cover: Option<Vec<u8>>,
}

fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let f = std::fs::File::open(path).map_err(|e| Error::io(path, e))?;
    util::read_limited(f, limit).map_err(|e| Error::io(path, e))
}

/// Enough of a text file to know what it is.
fn read_start(path: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    let f = std::fs::File::open(path).map_err(|e| Error::io(path, e))?;
    let mut out = Vec::new();
    f.take(64 * 1024).read_to_end(&mut out).map_err(|e| Error::io(path, e))?;
    Ok(out)
}

/// A book written as text, read whole to be shown or counted.
pub fn document(path: &Path, format: Format) -> Result<document::Document> {
    let doc = match format {
        Format::Txt => txt::read(path)?,
        Format::Rtf => rtf::read(path)?,
        Format::Docx => office::read_docx(path)?,
        Format::Odt => office::read_odt(path)?,
        other => return Err(Error::UnsupportedFormat(format!("{} is not a text document", other.as_str()))),
    };
    if doc.is_empty() { Err(Error::corrupt(format.as_str(), "there is no text in this file")) } else { Ok(doc) }
}

/// Extracts metadata and cover. Corrupt files yield `Err`, and the scanner
/// then records the book with metadata taken from its file name.
pub fn extract(path: &Path, format: Format) -> Result<Extracted> {
    let mut out = match format {
        Format::Epub => epub::extract(path)?,
        f if f.is_comic() => comic::extract(path)?,
        Format::Fb2 => fb2::extract(path)?,
        Format::Djvu => djvu::extract(path)?,
        // Their text is only read when the book is opened.
        Format::Docx => Extracted { metadata: office::docx_metadata(path)?, cover: None },
        Format::Odt => Extracted { metadata: office::odt_metadata(path)?, cover: None },
        Format::Txt => Extracted { metadata: txt::metadata(&txt::decode(&read_start(path)?)?), cover: None },
        Format::Rtf => {
            let doc = rtf::read(path)?;
            Extracted { cover: doc.cover(), metadata: doc.metadata }
        }
        Format::Mobi | Format::Azw3 => mobi::extract(path)?,
        Format::Pdf => pdf::extract(path)?,
        _ => audio::extract(path)?,
    };
    if format.is_comic() {
        util::fill_comic_from_path(&mut out.metadata, path);
    } else if format != Format::Audio {
        util::fill_from_path(&mut out.metadata, path);
    }
    util::normalize_metadata(&mut out.metadata);
    Ok(out)
}

/// Minimal metadata when the file cannot be read.
pub fn fallback(path: &Path, format: Format) -> Extracted {
    let mut out = Extracted::default();
    if format == Format::Audio {
        audio::fill_from_names(&mut out.metadata, path);
    } else if format.is_comic() {
        util::fill_comic_from_path(&mut out.metadata, path);
    } else {
        util::fill_from_path(&mut out.metadata, path);
    }
    util::normalize_metadata(&mut out.metadata);
    out
}
