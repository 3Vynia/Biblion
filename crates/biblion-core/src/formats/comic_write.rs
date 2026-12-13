//! Writes a comic's details inside its file, as ComicInfo.xml, where other
//! programs find them.
//!
//! A zip (CBZ) is written again in a hidden file beside it, checked whole and
//! only then put in its place, so a failure half way leaves the comic as it
//! was. RAR files cannot be written (the format does not allow it), and 7z and
//! tar comics are little understood elsewhere: all those get a CBZ copy, and
//! the original is not touched.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::comic::{self, Container};
use super::util::{is_image_name, read_limited};
use super::MAX_META_BYTES;
use crate::{Error, Metadata, Result};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Embedded {
    pub path: PathBuf,
    /// A new CBZ was made, next to the original.
    pub copied: bool,
}

/// The file the details would go to, and whether it is a copy.
pub fn target(path: &Path) -> Result<Embedded> {
    Ok(match comic::sniff(path)? {
        Container::Zip => Embedded { path: path.to_owned(), copied: false },
        _ => Embedded { path: path.with_extension("cbz"), copied: true },
    })
}

pub fn embed(path: &Path, m: &Metadata, cancel: &AtomicBool) -> Result<Embedded> {
    let mut out = target(path)?;
    if !out.copied {
        // A link keeps being a link: what it points to is written.
        out.path = path.canonicalize().map_err(|e| Error::io(path, e))?;
    }
    if out.copied && out.path.exists() {
        return Err(Error::AlreadyExists(out.path));
    }
    let name = out.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    // Hidden, and not a comic by its name: the scanner leaves it alone.
    let temp = Temp(out.path.with_file_name(format!(".{name}.biblion-part")));
    let file = File::create(&temp.0).map_err(|e| Error::io(&temp.0, e))?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    if out.copied {
        copy_pages(path, m, &mut zip, cancel)?;
    } else {
        rewrite_zip(path, m, &mut zip, cancel)?;
    }
    let file = zip.finish()?.into_inner().map_err(|e| Error::io(&temp.0, e.into_error()))?;
    file.sync_all().map_err(|e| Error::io(&temp.0, e))?;
    drop(file);

    check(path, &temp.0, cancel)?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&temp.0, meta.permissions());
    }
    if out.copied && out.path.exists() {
        return Err(Error::AlreadyExists(out.path));
    }
    std::fs::rename(&temp.0, &out.path).map_err(|e| Error::io(&out.path, e))?;
    Ok(out)
}

/// Removed when the work ends, unless it was renamed into place.
struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn stopped(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) { Err(Error::Cancelled) } else { Ok(()) }
}

fn is_info(name: &str) -> bool {
    name.rsplit('/').next().is_some_and(|f| f.eq_ignore_ascii_case("comicinfo.xml"))
}

type Out = ZipWriter<BufWriter<File>>;

fn add(zip: &mut Out, name: &str, bytes: &[u8]) -> Result<()> {
    // Images are compressed already.
    let method = if is_image_name(name) { CompressionMethod::Stored } else { CompressionMethod::Deflated };
    zip.start_file(name, SimpleFileOptions::default().compression_method(method))?;
    zip.write_all(bytes).map_err(|e| Error::corrupt("cbz", e))
}

fn rewrite_zip(path: &Path, m: &Metadata, zip: &mut Out, cancel: &AtomicBool) -> Result<()> {
    let mut from = comic::open_zip(path)?;
    zip.set_raw_comment(from.comment().into())?;
    let mut old = None;
    for i in 0..from.len() {
        stopped(cancel)?;
        let entry = from.by_index_raw(i)?;
        if entry.encrypted() {
            return Err(Error::corrupt("cbz", "it is protected with a password"));
        }
        let name = entry.name()?.into_owned();
        if is_info(&name) {
            drop(entry);
            let bytes = read_limited(from.by_index(i)?, MAX_META_BYTES).map_err(|e| Error::corrupt("cbz", e))?;
            old.get_or_insert(bytes);
        } else if entry.is_dir() {
            zip.add_directory(name, SimpleFileOptions::default())?;
        } else {
            zip.raw_copy_file(entry)?;
        }
    }
    add(zip, "ComicInfo.xml", comic_info(m, old.as_deref()).as_bytes())
}

fn copy_pages(path: &Path, m: &Metadata, zip: &mut Out, cancel: &AtomicBool) -> Result<()> {
    let mut old = None;
    comic::each_file(path, &mut |name, bytes| {
        stopped(cancel)?;
        if is_info(name) {
            old.get_or_insert(bytes);
            return Ok(());
        }
        if name.starts_with('/') || name.split('/').any(|p| p == ".." || p.contains(':')) {
            return Err(Error::corrupt("comic", format!("odd file name: {name}")));
        }
        add(zip, name, &bytes)
    })?;
    add(zip, "ComicInfo.xml", comic_info(m, old.as_deref()).as_bytes())
}

/// The new file has the same pages, and all of it can be read.
fn check(before: &Path, after: &Path, cancel: &AtomicBool) -> Result<()> {
    let pages = comic::list_pages(after)?;
    if pages.is_empty() || pages != comic::list_pages(before)? {
        return Err(Error::corrupt("cbz", "the new file does not have the same pages"));
    }
    let mut zip = comic::open_zip(after)?;
    for i in 0..zip.len() {
        stopped(cancel)?;
        // Reading to the end checks each file against its checksum.
        std::io::copy(&mut zip.by_index(i)?, &mut std::io::sink()).map_err(|e| Error::corrupt("cbz", e))?;
    }
    Ok(())
}

/// Every element of ComicInfo 2.0, in the order its schema asks for.
const ORDER: &[&str] = &[
    "Title", "Series", "Number", "Count", "Volume", "AlternateSeries", "AlternateNumber", "AlternateCount", "Summary", "Notes", "Year",
    "Month", "Day", "Writer", "Penciller", "Inker", "Colorist", "Letterer", "CoverArtist", "Editor", "Translator", "Publisher", "Imprint",
    "Genre", "Tags", "Web", "PageCount", "LanguageISO", "Format", "BlackAndWhite", "Manga", "Characters", "Teams", "Locations",
    "ScanInformation", "StoryArc", "StoryArcNumber", "SeriesGroup", "AgeRating", "Pages", "CommunityRating", "MainCharacterOrTeam",
    "Review", "GTIN",
];
/// The ones Biblion keeps; the others stay as they were.
const OURS: &[&str] = &["Title", "Series", "Number", "Summary", "Year", "Month", "Day", "Writer", "Publisher", "Genre", "Tags", "LanguageISO"];

fn comic_info(m: &Metadata, old: Option<&[u8]>) -> String {
    let old = old.map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let doc = roxmltree::Document::parse(old.trim_start_matches('\u{feff}')).ok();
    let mut items: Vec<(String, String)> = Vec::new();
    let mut pencillers = Vec::new();
    if let Some(doc) = &doc {
        for node in doc.root_element().children().filter(|n| n.is_element()) {
            let tag = node.tag_name().name();
            if OURS.contains(&tag) {
                continue;
            }
            if tag == "Penciller" {
                pencillers = node.text().unwrap_or("").split(',').map(|s| s.trim().to_lowercase()).collect();
            }
            items.push((tag.to_owned(), doc.input_text()[node.range()].to_owned()));
        }
    }

    let mut put = |tag: &str, value: Option<String>| {
        if let Some(v) = value.map(|v| escape(v.trim())).filter(|v| !v.is_empty()) {
            items.push((tag.to_owned(), format!("<{tag}>{v}</{tag}>")));
        }
    };
    // Names are separated by commas, so they cannot have their own.
    let list = |names: &mut dyn Iterator<Item = &String>| Some(names.map(|n| n.replace(',', " ").split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(", "));
    put("Title", m.title.clone());
    put("Series", m.series.clone());
    put("Number", m.series_index.map(|n| n.to_string()));
    put("Summary", m.description.clone());
    let mut date = m.published.as_deref().unwrap_or("").split(['-', 'T']);
    let mut part = |digits: usize| date.next().filter(|p| p.len() == digits).and_then(|p| p.parse::<u16>().ok()).map(|n| n.to_string());
    let (year, month, day) = (part(4), part(2), part(2));
    put("Month", year.as_ref().and(month.clone()));
    put("Day", year.as_ref().and(month).and(day));
    put("Year", year);
    put("Writer", list(&mut m.authors.iter().filter(|a| !pencillers.contains(&a.trim().to_lowercase()))));
    put("Publisher", m.publisher.clone());
    put("Genre", list(&mut m.tags.iter()));
    put("LanguageISO", m.language.clone());

    items.sort_by_key(|(tag, _)| ORDER.iter().position(|t| t == tag).unwrap_or(ORDER.len()));
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\">\n");
    for (_, item) in &items {
        xml.push_str("  ");
        xml.push_str(item);
        xml.push('\n');
    }
    xml.push_str("</ComicInfo>\n");
    xml
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\n' | '\t' => out.push(c),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really, but it starts like one";
    const GO: AtomicBool = AtomicBool::new(false);

    fn details() -> Metadata {
        Metadata {
            title: Some("Blame! <1> & more".into()),
            series: Some("Blame!".into()),
            series_index: Some(1.0),
            authors: vec!["Nihei, Tsutomu".into(), "Ana Artist".into()],
            published: Some("1997-03".into()),
            description: Some("A city.\n\nIt grows.\u{1}".into()),
            tags: vec!["Manga".into(), "Sci-Fi".into()],
            ..Default::default()
        }
    }

    fn cbz(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(BufWriter::new(File::create(path).unwrap()));
        for (name, bytes) in files {
            add(&mut zip, name, bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    fn left(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_cbz_keeps_its_pages_and_what_it_knew() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.cbz");
        let old = "<ComicInfo><Title>Old</Title><Penciller>Ana Artist</Penciller><Manga>YesAndRightToLeft</Manga><Pages><Page Image=\"0\" Type=\"FrontCover\"/></Pages></ComicInfo>";
        cbz(&path, &[("p/02.png", PNG), ("p/01.png", PNG), ("p/ComicInfo.xml", old.as_bytes()), ("notes.txt", b"hi")]);
        assert_eq!(embed(&path, &details(), &GO).unwrap(), Embedded { path: path.canonicalize().unwrap(), copied: false });

        assert_eq!(comic::list_pages(&path).unwrap(), ["p/01.png", "p/02.png"]);
        let m = comic::extract(&path).unwrap().metadata;
        assert_eq!(m.title.as_deref(), Some("Blame! <1> & more"));
        assert_eq!((m.series.as_deref(), m.series_index), (Some("Blame!"), Some(1.0)));
        assert_eq!(m.authors, ["Nihei Tsutomu", "Ana Artist"]);
        assert_eq!(m.description.as_deref(), Some("A city.\n\nIt grows."));
        assert_eq!(m.published.as_deref(), Some("1997-03"));
        assert_eq!(m.tags, ["Manga", "Sci-Fi"]);
        let mut zip = comic::open_zip(&path).unwrap();
        assert!(zip.by_name("p/ComicInfo.xml").is_err(), "only one ComicInfo stays");
        let xml = std::io::read_to_string(zip.by_name("ComicInfo.xml").unwrap()).unwrap();
        assert!(xml.contains("<Manga>YesAndRightToLeft</Manga>") && xml.contains("Type=\"FrontCover\""));
        assert!(xml.find("<Title>") < xml.find("<Penciller>") && xml.find("<Penciller>") < xml.find("<Pages>"));
        assert!(zip.by_name("notes.txt").is_ok());
        assert_eq!(left(dir.path()), ["a.cbz"]);
    }

    #[test]
    fn other_comics_get_a_copy_and_stay_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.cbt");
        let mut tar = tar::Builder::new(File::create(&path).unwrap());
        for name in ["1.png", "2.png"] {
            let mut h = tar::Header::new_ustar();
            h.set_size(PNG.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, name, PNG).unwrap();
        }
        tar.into_inner().unwrap();
        let before = std::fs::read(&path).unwrap();

        let done = embed(&path, &details(), &GO).unwrap();
        assert!(done.copied);
        assert_eq!(comic::list_pages(&done.path).unwrap(), ["1.png", "2.png"]);
        assert_eq!(comic::extract(&done.path).unwrap().metadata.series.as_deref(), Some("Blame!"));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        // A copy that is already there is not replaced.
        assert!(matches!(embed(&path, &details(), &GO), Err(Error::AlreadyExists(_))));
        assert_eq!(left(dir.path()), ["a.cbt", "a.cbz"]);
    }

    #[test]
    fn a_failure_leaves_the_comic_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.cbz");
        cbz(&path, &[("1.png", PNG), ("2.png", PNG)]);
        let good = std::fs::read(&path).unwrap();
        assert!(matches!(embed(&path, &details(), &AtomicBool::new(true)), Err(Error::Cancelled)));
        assert_eq!(std::fs::read(&path).unwrap(), good);

        // A damaged page is noticed before anything is replaced.
        let mut bad = good.clone();
        let at = bad.windows(6).position(|w| w == b"really").unwrap();
        bad[at] = b'X';
        std::fs::write(&path, &bad).unwrap();
        assert!(embed(&path, &details(), &GO).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bad);
        assert_eq!(left(dir.path()), ["a.cbz"]);
    }

    /// `BIBLION_CBR=/path/to/a.cbr`: a real RAR comic, copied to a temporary folder first.
    #[test]
    #[ignore]
    fn live_cbr() {
        let Ok(source) = std::env::var("BIBLION_CBR") else { return };
        let dir = tempfile::tempdir_in(std::env::var("BIBLION_TMP").unwrap()).unwrap();
        let path = dir.path().join("a.cbr");
        std::fs::copy(source, &path).unwrap();
        let start = std::time::Instant::now();
        let done = embed(&path, &details(), &GO).unwrap();
        println!("{} pages, {} -> {} bytes in {:?}", comic::list_pages(&done.path).unwrap().len(), path.metadata().unwrap().len(), done.path.metadata().unwrap().len(), start.elapsed());
        assert_eq!(comic::read_page(&path, 3).unwrap(), comic::read_page(&done.path, 3).unwrap());
    }
}
