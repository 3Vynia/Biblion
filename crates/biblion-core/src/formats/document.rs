//! Text documents (TXT, DOCX, ODT, RTF) as books. Each format is read into a
//! [`Document`], which is written as a small EPUB in memory when the book is
//! opened, so the one reader serves them all: themes, highlights, search…
//!
//! Highlights and positions point into that EPUB, so the same file must
//! always give the same structure: changing how blocks or chapters are made
//! moves what the user marked in books already read.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

use super::util::{collapse_ws, looks_like_image};
use crate::{BookStats, Metadata, Result};

/// A chapter longer than this goes on in another file: the reader lays out
/// one file at a time.
const MAX_CHAPTER: usize = 160 * 1024;
/// Most images a document may carry, in bytes.
const MAX_IMAGES: usize = 256 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct Document {
    pub metadata: Metadata,
    files: Vec<String>,
    /// Contents: level (1…), title, file, anchor.
    toc: Vec<(u8, String, usize, usize)>,
    images: Vec<(String, Vec<u8>)>,
    image_bytes: usize,
    notes: Vec<String>,
    words: u64,
    characters: u64,
    /// Tables and lists open now: a file never ends inside one.
    nested: usize,
}

/// Text ready for XML: escaped, without the characters XML cannot hold.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' => out.push(c),
            c if c < ' ' || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

impl Document {
    pub fn new(metadata: Metadata) -> Self {
        Self { metadata, ..Default::default() }
    }

    /// A block of the text as XHTML, and its plain text.
    pub fn block(&mut self, html: &str, plain: &str) {
        if self.files.is_empty() || (self.nested == 0 && self.files.last().is_some_and(|f| f.len() > MAX_CHAPTER)) {
            self.files.push(String::new());
        }
        let count = |tags: [&str; 3]| tags.iter().map(|t| html.matches(t).count()).sum::<usize>();
        self.nested = (self.nested + count(["<table>", "<ul>", "<ol>"])).saturating_sub(count(["</table>", "</ul>", "</ol>"]));
        self.files.last_mut().unwrap().push_str(html);
        self.words += plain.split_whitespace().count() as u64;
        self.characters += plain.chars().filter(|c| !c.is_whitespace()).count() as u64;
    }

    /// A paragraph, or a heading when it reads like one ("Chapter 3"): many
    /// documents never mark them. `style` is CSS for the paragraph.
    pub fn paragraph(&mut self, html: &str, plain: &str, style: &str) {
        if is_chapter_title(plain) {
            return self.heading(1, html, plain);
        }
        let style = if style.is_empty() { String::new() } else { format!(" style=\"{style}\"") };
        self.block(&format!("<p{style}>{html}</p>\n"), plain);
    }

    /// The two upper levels start a new file, like chapters do.
    pub fn heading(&mut self, level: u8, html: &str, plain: &str) {
        let title = collapse_ws(plain);
        let level = level.clamp(1, 6);
        if title.is_empty() {
            return self.block(&format!("<p>{html}</p>\n"), plain);
        }
        // "Part One" followed by "Chapter 1" stay together.
        if level <= 2 && self.nested == 0 && self.files.last().is_some_and(|f| f.contains("<p") || f.contains("<table") || f.contains("<li")) {
            self.files.push(String::new());
        }
        let anchor = self.toc.len();
        self.block(&format!("<h{level} id=\"h{anchor}\">{html}</h{level}>\n"), plain);
        if level <= 3 {
            self.toc.push((level, title, self.files.len() - 1, anchor));
        }
    }

    /// Keeps an image and gives the XHTML that shows it; nothing for kinds
    /// the reader cannot show (EMF, WMF…).
    pub fn image(&mut self, bytes: Vec<u8>) -> String {
        if !looks_like_image(&bytes) || self.image_bytes + bytes.len() > MAX_IMAGES {
            return String::new();
        }
        let index = self.images.iter().position(|(_, b)| *b == bytes).unwrap_or_else(|| {
            let ext = match bytes[0] {
                0xff => "jpg",
                0x89 => "png",
                b'G' => "gif",
                b'R' => "webp",
                _ => "bmp",
            };
            self.image_bytes += bytes.len();
            self.images.push((format!("i{}.{ext}", self.images.len()), bytes));
            self.images.len() - 1
        });
        format!("<img src=\"{}\" alt=\"\"/>", self.images[index].0)
    }

    /// A footnote; gives the XHTML of the mark that opens it.
    pub fn note(&mut self, html: &str) -> String {
        self.notes.push(html.to_owned());
        let n = self.notes.len();
        format!("<a epub:type=\"noteref\" href=\"notes.xhtml#n{n}\"><sup>{n}</sup></a>")
    }

    pub fn is_empty(&self) -> bool {
        self.characters == 0 && self.images.is_empty()
    }

    pub fn stats(&self) -> BookStats {
        BookStats::new(self.words, self.characters, self.toc.len() as u32, self.images.len() as u32)
    }

    /// The first picture, when the document opens with it.
    pub fn cover(&self) -> Option<Vec<u8>> {
        let first = self.files.first()?;
        let before = &first[..first.find("<img src=\"i0.")?];
        (super::util::strip_html(before).len() < 200).then(|| self.images[0].1.clone())
    }

    pub fn to_epub(&self) -> Result<Vec<u8>> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        // It never leaves memory: compressing it would only take time.
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let mut add = |name: &str, bytes: &[u8]| -> Result<()> {
            zip.start_file(name, stored)?;
            zip.write_all(bytes).map_err(|e| crate::Error::corrupt("document", e))
        };
        let language = escape(self.metadata.language.as_deref().unwrap_or(""));
        let page = |body: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{language}\" lang=\"{language}\"><head><title></title><link rel=\"stylesheet\" href=\"style.css\"/></head><body>\n{body}</body></html>"
            )
        };
        add("mimetype", b"application/epub+zip")?;
        add(
            "META-INF/container.xml",
            br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
        )?;
        add("style.css", STYLE.as_bytes())?;

        let (mut manifest, mut spine) = (String::new(), String::new());
        for (i, body) in self.files.iter().enumerate() {
            add(&format!("c{i}.xhtml"), page(body).as_bytes())?;
            manifest += &format!("<item id=\"c{i}\" href=\"c{i}.xhtml\" media-type=\"application/xhtml+xml\"/>");
            spine += &format!("<itemref idref=\"c{i}\"/>");
        }
        if !self.notes.is_empty() {
            let notes: String = self
                .notes
                .iter()
                .enumerate()
                .map(|(i, n)| format!("<aside epub:type=\"footnote\" id=\"n{0}\"><p>{0}. {n}</p></aside>\n", i + 1))
                .collect();
            add("notes.xhtml", page(&notes).as_bytes())?;
            manifest += "<item id=\"notes\" href=\"notes.xhtml\" media-type=\"application/xhtml+xml\"/>";
            spine += "<itemref idref=\"notes\" linear=\"no\"/>";
        }
        for (i, (name, bytes)) in self.images.iter().enumerate() {
            add(name, bytes)?;
            let kind = match name.rsplit('.').next() {
                Some("jpg") => "jpeg",
                Some(ext) => ext,
                None => "png",
            };
            manifest += &format!("<item id=\"i{i}\" href=\"{name}\" media-type=\"image/{kind}\"/>");
        }
        let mut at = 0;
        let nav = format!("<nav epub:type=\"toc\">{}</nav>", nav_list(&self.toc, &mut at, 0));
        add("nav.xhtml", page(&nav).as_bytes())?;
        let title = escape(self.metadata.title.as_deref().unwrap_or("Untitled"));
        let opf = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"id\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"id\">biblion</dc:identifier><dc:title>{title}</dc:title><dc:language>{language}</dc:language></metadata><manifest><item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/><item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>{manifest}</manifest><spine>{spine}</spine></package>"
        );
        add("book.opf", opf.as_bytes())?;
        Ok(zip.finish()?.into_inner())
    }
}

const STYLE: &str = "h1,h2,h3{text-align:center;line-height:1.3;margin:1.6em 0 1em}p{margin:0;text-indent:1.4em}h1+p,h2+p,h3+p{text-indent:0}p.verse{text-indent:0;margin:1em 0 1em 1.4em}img{max-width:100%}table{border-collapse:collapse;margin:1em 0}td{border:1px solid;padding:.3em .6em;vertical-align:top}td p{text-indent:0}hr{width:30%;margin:1.5em auto}";

/// Nested lists out of a flat run of levels.
fn nav_list(toc: &[(u8, String, usize, usize)], at: &mut usize, above: u8) -> String {
    let mut out = String::from("<ol>");
    while let Some((level, title, file, anchor)) = toc.get(*at) {
        if *level <= above {
            break;
        }
        *at += 1;
        out += &format!("<li><a href=\"c{file}.xhtml#h{anchor}\">{}</a>", escape(title));
        if toc.get(*at).is_some_and(|next| next.0 > *level) {
            out += &nav_list(toc, at, *level);
        }
        out += "</li>";
    }
    out + "</ol>"
}

/// Words that name a part of a book and need a number after them…
const NUMBERED: &[&str] = &[
    "chapter", "part", "book", "section", "volume", "act", "scene", "capítulo", "capitulo", "parte", "libro", "sección", "tomo", "acto",
    "escena", "chapitre", "partie", "livre", "kapitel", "teil", "buch", "capitolo", "глава", "часть",
];
/// …and words that stand alone.
const ALONE: &[&str] = &[
    "prologue", "epilogue", "preface", "foreword", "introduction", "contents", "afterword", "prólogo", "prologo", "epílogo", "epilogo",
    "prefacio", "introducción", "introduccion", "índice", "prologue.", "épilogue", "préface", "vorwort", "nachwort", "einleitung", "prologo.",
    "пролог", "эпилог",
];
const NUMBER_WORDS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "first", "second", "third", "fourth",
    "fifth", "last", "the", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once", "doce", "primero",
    "primera", "segundo", "segunda", "tercero", "tercera", "cuarto", "cuarta", "quinto", "quinta", "único", "unico", "premier", "première",
    "erster", "erstes", "primo", "prima", "secondo", "seconda", "первая", "вторая", "третья",
];

fn is_number(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric());
    !w.is_empty() && (w.chars().all(|c| c.is_ascii_digit()) && w.len() < 4 || is_roman(w))
}

fn is_roman(w: &str) -> bool {
    !w.is_empty() && w.len() < 9 && (w.chars().all(|c| "IVXLC".contains(c)) || w.chars().all(|c| "ivxlc".contains(c)))
}

/// "Chapter 3", "CAPÍTULO IV. El viaje", "Prólogo", and not "Part of me…".
pub fn is_chapter_title(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.len() > 160 || text.chars().count() > 80 {
        return false;
    }
    let mut words = text.split_whitespace();
    let first = words.next().unwrap_or("").to_lowercase();
    let first = first.trim_matches(|c: char| !c.is_alphanumeric());
    let second = words.next();
    if ALONE.contains(&first) {
        return second.is_none();
    }
    // A sentence that happens to begin like one: "Part two was harder."
    let sentence = text.ends_with([',', ';']) || (text.ends_with('.') && text.split_whitespace().count() > 8);
    NUMBERED.contains(&first)
        && !sentence
        && second.is_some_and(|w| {
            let clean = w.to_lowercase();
            let clean = clean.trim_matches(|c: char| !c.is_alphanumeric());
            is_number(w) && !matches!(w, "i" | "c" | "l" | "x") || (NUMBER_WORDS.contains(&clean) && text.split_whitespace().count() <= 6)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_titles() {
        for t in ["Chapter 3", "CAPÍTULO IV. El viaje", "Prólogo", "PART ONE", "Libro primero", "Book the First", "Chapter 12: The End", "Глава 2"] {
            assert!(is_chapter_title(t), "{t}");
        }
        for t in ["Part of me was glad", "Book a table", "Introduction to algebra", "", "Parte de la casa", "Part two of the plan was harder than the first.", "Libro a libro"] {
            assert!(!is_chapter_title(t), "{t}");
        }
    }

    #[test]
    fn an_epub_with_chapters_notes_and_images() {
        let mut d = Document::default();
        d.metadata.title = Some("A & B".into());
        d.paragraph("Before &lt;it&gt;", "Before <it>", "");
        d.heading(1, "One", "One");
        let img = d.image([&b"\x89PNG"[..], &[0; 20]].concat());
        assert_eq!(d.image(b"not an image".to_vec()), "");
        let note = d.note("A note");
        d.block(&format!("<p>{img}{note}</p>"), "");
        d.heading(3, "Inside", "Inside");
        d.heading(1, "Two", "Two");
        assert_eq!(d.files.len(), 3);
        d.heading(2, "Two, first", "Two, first");
        assert_eq!(d.files.len(), 3, "a heading right after a heading stays with it");
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("x.epub");
        std::fs::write(&path, d.to_epub().unwrap()).unwrap();
        // Our own EPUB reader understands it: every file is valid XML.
        let m = super::super::epub::extract(&path).unwrap().metadata;
        assert_eq!(m.title.as_deref(), Some("A & B"));
        let s = super::super::epub::analyze(&path).unwrap();
        assert_eq!((s.chapters, s.images), (4, 1));
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).unwrap();
            let name = f.name().unwrap().into_owned();
            if name.ends_with("ml") || name.ends_with(".opf") {
                let mut s = String::new();
                std::io::Read::read_to_string(&mut f, &mut s).unwrap();
                roxmltree::Document::parse(&s).unwrap_or_else(|e| panic!("{name}: {e}\n{s}"));
            }
        }
    }

    #[test]
    fn long_books_are_cut_between_blocks_only() {
        let mut d = Document::default();
        let long = "word ".repeat(MAX_CHAPTER / 4);
        d.block("<table>", "");
        for _ in 0..3 {
            d.block(&format!("<tr><td>{long}</td></tr>"), &long);
            d.heading(1, "Inside", "Inside");
        }
        d.block("</table>", "");
        assert_eq!(d.files.len(), 1);
        d.paragraph("after", "after", "");
        assert_eq!(d.files.len(), 2);
    }

    #[test]
    fn control_characters_never_reach_the_xml() {
        assert_eq!(escape("a\u{1}<b>\u{ffff}&\t"), "a&lt;b&gt;&amp;\t");
    }
}
