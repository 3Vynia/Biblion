//! Plain text: finds its encoding, and turns lines back into paragraphs,
//! verses and chapters.

use std::path::Path;

use super::document::{escape, is_chapter_title, Document};
use super::util::collapse_ws;
use crate::{Error, Metadata, Result};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
/// Shorter files are notes, licences and lists, not books.
const MIN_BYTES: u64 = 4 * 1024;

/// Whether a `.txt` found in a library folder may be a book.
pub fn may_be_book(path: &Path, size: u64) -> bool {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    const NOT_BOOKS: &[&str] =
        &["readme", "read me", "leeme", "léeme", "license", "licence", "licencia", "changelog", "requirements", "robots", "index", "filelist", "cmakelists"];
    size >= MIN_BYTES && !NOT_BOOKS.iter().any(|n| stem == *n || stem.starts_with(&format!("{n} ")) || stem.starts_with(&format!("{n}_")))
}

/// Text in whatever encoding it was saved.
pub fn decode(bytes: &[u8]) -> Result<String> {
    if let Some((encoding, skip)) = encoding_rs::Encoding::for_bom(bytes) {
        return Ok(encoding.decode_without_bom_handling(&bytes[skip..]).0.into_owned());
    }
    if bytes.iter().take(64 * 1024).filter(|b| **b == 0).count() > 2 {
        return Err(Error::corrupt("txt", "this is not text"));
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(s.to_owned());
    }
    let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    detector.feed(bytes, true);
    let encoding = detector.guess(None, chardetng::Utf8Detection::Allow);
    Ok(encoding.decode_without_bom_handling(bytes).0.into_owned())
}

pub fn read(path: &Path) -> Result<Document> {
    Ok(parse(&decode(&super::read_file(path, MAX_BYTES)?)?))
}

/// Project Gutenberg and others begin with "Title: …", "Author: …".
pub fn metadata(text: &str) -> Metadata {
    let mut m = Metadata::default();
    for line in text.lines().take(60) {
        let Some((key, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        if value.is_empty() || value.len() > 200 {
            continue;
        }
        match key.trim().to_lowercase().as_str() {
            "title" | "título" | "titulo" if m.title.is_none() => m.title = Some(value.into()),
            "author" | "autor" if m.authors.is_empty() => m.authors.push(value.into()),
            "language" => {
                const CODES: &[(&str, &str)] =
                    &[("english", "en"), ("spanish", "es"), ("french", "fr"), ("german", "de"), ("italian", "it"), ("portuguese", "pt"), ("dutch", "nl"), ("finnish", "fi"), ("latin", "la")];
                m.language = CODES.iter().find(|(name, _)| value.eq_ignore_ascii_case(name)).map(|(_, code)| (*code).to_owned());
            }
            _ => {}
        }
    }
    // One of them alone may well be part of the story.
    if m.title.is_some() && !m.authors.is_empty() { m } else { Metadata::default() }
}

fn parse(text: &str) -> Document {
    let mut doc = Document::new(metadata(text));
    let text = text.replace("\r\n", "\n").replace(['\r', '\u{c}', '\u{2028}'], "\n").replace('\u{2029}', "\n\n");
    let lines: Vec<&str> = text.split('\n').map(str::trim_end).collect();

    let mut lengths: Vec<usize> = lines.iter().filter(|l| !l.is_empty()).map(|l| l.chars().count()).collect();
    lengths.sort_unstable();
    let at = |share: f64| lengths.get((lengths.len() as f64 * share) as usize).copied().unwrap_or(0);
    // Lines cut at a width all end near it. When some go far past the rest,
    // every line is a paragraph already.
    let width = at(0.9);
    let wrapped = width <= 100 && at(0.98) <= width + 25;
    let blanks = lines.len() - lengths.len();
    let spaced = blanks * 25 > lengths.len();

    let mut block: Vec<&str> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let new_paragraph = if !wrapped {
            true
        } else if spaced {
            false // only blank lines part them
        } else {
            let indented = line.starts_with([' ', '\t', '\u{3000}']);
            let last_was_short = i > 0 && lines[i - 1].chars().count() < width * 3 / 5;
            indented || last_was_short || is_chapter_title(line)
        };
        if line.is_empty() || new_paragraph {
            flush(&mut doc, &mut block, width);
        }
        if !line.is_empty() {
            block.push(line);
        }
    }
    flush(&mut doc, &mut block, width);
    doc
}

fn flush(doc: &mut Document, block: &mut Vec<&str>, width: usize) {
    let lines = std::mem::take(block);
    if lines.is_empty() {
        return;
    }
    let joined = collapse_ws(&lines.join(" "));
    let marks_only = !joined.chars().any(char::is_alphanumeric);
    if marks_only {
        return doc.block("<hr/>\n", "");
    }
    // "CHAPTER I." with its name on the next line.
    if lines.len() <= 3 && is_chapter_title(lines[0]) && joined.chars().count() <= 120 {
        return doc.heading(1, &escape(&joined), &joined);
    }
    let alone_number = lines.len() == 1 && joined.len() < 8 && joined.trim_end_matches('.').chars().all(|c| "IVXLC".contains(c));
    if alone_number {
        return doc.heading(2, &escape(&joined), &joined);
    }
    // Several lines, all well short of the width: verse, or a list.
    if lines.len() > 1 && lines.iter().all(|l| l.chars().count() < width * 4 / 5) {
        let html: Vec<String> = lines.iter().map(|l| escape(l.trim())).collect();
        return doc.block(&format!("<p class=\"verse\">{}</p>\n", html.join("<br/>")), &joined);
    }
    doc.block(&format!("<p>{}</p>\n", escape(&joined)), &joined);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(text: &str) -> String {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("x.epub");
        std::fs::write(&path, parse(text).to_epub().unwrap()).unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        let mut out = String::new();
        let mut i = 0;
        while let Ok(mut f) = zip.by_name(&format!("c{i}.xhtml")) {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut f, &mut s).unwrap();
            out += s.split("<body>\n").nth(1).unwrap().trim_end_matches("</body></html>");
            i += 1;
        }
        out
    }

    #[test]
    fn old_encodings_keep_their_accents() {
        let spanish = "El corazón de la niña latía más rápido. ¿Qué pasó después? Nadie lo supo jamás, señor.".repeat(3);
        let (latin, ..) = encoding_rs::WINDOWS_1252.encode(&spanish);
        assert_eq!(decode(&latin).unwrap(), spanish);
        let russian = "Все счастливые семьи похожи друг на друга, каждая несчастливая семья несчастлива по-своему.".repeat(3);
        let (cyrillic, ..) = encoding_rs::WINDOWS_1251.encode(&russian);
        assert_eq!(decode(&cyrillic).unwrap(), russian);
        let utf16: Vec<u8> = [0xff, 0xfe].into_iter().chain("niño".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode(&utf16).unwrap(), "niño");
        assert!(decode(&[0, 1, 2, 0, 0, 0]).is_err());
    }

    #[test]
    fn wrapped_lines_become_paragraphs_and_verse_stays() {
        let long = "It was a bright cold day in April, and all the clocks were\nstriking thirteen while the wind went on & on along the\nlong street.";
        let text = format!("CHAPTER I.\nThe Clock\n\n{long}\n\n{long}\n\nRoses are red,\nViolets are blue\n\n* * *\n\nCHAPTER II.\n\n{long}\n");
        let out = html(&text);
        assert!(out.contains(">CHAPTER I. The Clock</h1>"), "{out}");
        assert!(out.contains("clocks were striking thirteen while the wind went on &amp; on along the long street.</p>"), "{out}");
        assert!(out.contains("Roses are red,<br/>Violets are blue"), "{out}");
        assert!(out.contains("<hr/>") && out.contains(">CHAPTER II.</h1>"), "{out}");
    }

    #[test]
    fn one_paragraph_per_line() {
        let a = "Una línea muy larga que nadie ha cortado, ".repeat(6);
        let out = html(&format!("Capítulo 1\n{a}\n—Corta —dijo.\n{a}"));
        assert_eq!(out.matches("<p>").count(), 3, "{out}");
        assert!(out.contains(">Capítulo 1</h1>"));
    }

    #[test]
    fn headers_and_files_that_are_not_books() {
        let m = metadata("The Project Gutenberg eBook\n\nTitle: Frankenstein\n\nAuthor: Mary Shelley\n\nLanguage: English\n");
        assert_eq!((m.title.as_deref(), m.authors.len(), m.language.as_deref()), (Some("Frankenstein"), 1, Some("en")));
        assert!(metadata("Title: of a story\n").title.is_none());
        assert!(may_be_book(Path::new("/b/Dracula.txt"), 90_000));
        assert!(!may_be_book(Path::new("/b/Dracula.txt"), 300));
        assert!(!may_be_book(Path::new("/b/README.txt"), 90_000) && !may_be_book(Path::new("/b/leeme_primero.txt"), 90_000));
        assert!(may_be_book(Path::new("/b/Indexes of desire.txt"), 90_000));
    }
}
