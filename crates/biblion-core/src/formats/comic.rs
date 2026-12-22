//! Comics: CBZ (zip), CBR (rar), CB7 (7z) and CBT (tar). The real container is detected from the
//! magic bytes, because .cbr files that are really zips (and vice versa) are common.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use zip::ZipArchive;

use super::util::{zip_names, is_image_name, looks_like_image, natural_cmp, read_limited};
use super::{Extracted, MAX_COVER_BYTES, MAX_META_BYTES};
use crate::{Error, Metadata, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Container {
    Zip,
    Rar,
    SevenZip,
    Tar,
}

pub(super) fn sniff(path: &Path) -> Result<Container> {
    let mut f = File::open(path).map_err(|e| Error::io(path, e))?;
    let mut magic = Vec::new();
    f.by_ref().take(264).read_to_end(&mut magic).map_err(|e| Error::io(path, e))?;
    if magic.starts_with(b"PK") {
        Ok(Container::Zip)
    } else if magic.starts_with(b"Rar!") {
        Ok(Container::Rar)
    } else if magic.starts_with(b"7z\xbc\xaf\x27\x1c") {
        Ok(Container::SevenZip)
    } else if magic.get(257..262) == Some(b"ustar") || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cbt")) {
        // Old tars carry no mark, so the extension is all there is to go by.
        Ok(Container::Tar)
    } else {
        Err(Error::corrupt("comic", "unknown container (not zip, rar, 7z or tar)"))
    }
}

fn is_page(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    is_image_name(name)
        && !lower.starts_with("__macosx/")
        && !lower.rsplit('/').next().is_some_and(|f| f.starts_with('.'))
}

fn entry_names(path: &Path) -> Result<Vec<String>> {
    match sniff(path)? {
        Container::Zip => Ok(zip_names(&open_zip(path)?)),
        Container::Rar => rar::list(path),
        Container::SevenZip => sevenz::list(path),
        Container::Tar => tarball::list(path),
    }
}

/// Page list (entry names) in reading order.
pub fn list_pages(path: &Path) -> Result<Vec<String>> {
    let mut names = entry_names(path)?;
    names.retain(|n| is_page(n));
    names.sort_by(|a, b| natural_cmp(a, b));
    Ok(names)
}

/// Bytes of page `index` (0 = cover).
pub fn read_page(path: &Path, index: usize) -> Result<Vec<u8>> {
    let pages = list_pages(path)?;
    let name = pages.get(index).ok_or_else(|| Error::NotFound(format!("page {index}")))?;
    let page = if sniff(path)? == Container::SevenZip { sevenz::read_kept(path, name, MAX_COVER_BYTES)? } else { read_entry(path, name, MAX_COVER_BYTES)? };
    page.ok_or_else(|| Error::NotFound(name.clone()))
}

pub(super) fn open_zip(path: &Path) -> Result<ZipArchive<BufReader<File>>> {
    let f = File::open(path).map_err(|e| Error::io(path, e))?;
    Ok(ZipArchive::new(BufReader::new(f))?)
}

fn read_entry(path: &Path, name: &str, limit: u64) -> Result<Option<Vec<u8>>> {
    match sniff(path)? {
        Container::Zip => {
            let mut zip = open_zip(path)?;
            let Ok(entry) = zip.by_name(name) else { return Ok(None) };
            Ok(Some(read_limited(entry, limit).map_err(|e| Error::corrupt("cbz", e))?))
        }
        Container::Rar => rar::read(path, name, limit),
        Container::SevenZip => sevenz::read(path, name, limit),
        Container::Tar => tarball::read(path, name, limit),
    }
}

/// A file this big inside a comic is not a page.
const MAX_FILE: u64 = 512 * 1024 * 1024;

/// Reads every file of a comic that is not a zip, in the order it keeps them.
pub(super) fn each_file(path: &Path, f: &mut dyn FnMut(&str, Vec<u8>) -> Result<()>) -> Result<()> {
    match sniff(path)? {
        Container::Zip => Err(Error::UnsupportedFormat("zip".into())),
        Container::Rar => rar::each(path, f),
        Container::SevenZip => sevenz::each(path, f),
        Container::Tar => tarball::each(path, f),
    }
}

pub fn extract(path: &Path) -> Result<Extracted> {
    let mut names = entry_names(path)?;
    let comic_info = names.iter().find(|n| n.eq_ignore_ascii_case("comicinfo.xml") || n.to_ascii_lowercase().ends_with("/comicinfo.xml")).cloned();
    names.retain(|n| is_page(n));
    names.sort_by(|a, b| natural_cmp(a, b));

    let mut metadata = Metadata { page_count: Some(names.len() as u32), ..Default::default() };
    if let Some(ci) = comic_info {
        if let Some(bytes) = read_entry(path, &ci, MAX_META_BYTES)? {
            parse_comic_info(&String::from_utf8_lossy(&bytes), &mut metadata);
        }
    }
    // Cover: the first page that really is an image.
    let mut cover = None;
    for name in names.iter().take(3) {
        if let Some(b) = read_entry(path, name, MAX_COVER_BYTES)? {
            if looks_like_image(&b) {
                cover = Some(b);
                break;
            }
        }
    }
    Ok(Extracted { metadata, cover })
}

/// ComicInfo.xml (ComicRack format).
fn parse_comic_info(xml: &str, m: &mut Metadata) {
    let Ok(doc) = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')) else { return };
    let get = |tag: &str| {
        doc.descendants()
            .find(|n| n.tag_name().name() == tag)
            .and_then(|n| n.text())
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
    };
    m.series = get("Series");
    m.series_index = get("Number").and_then(|n| n.parse().ok());
    m.title = get("Title").or_else(|| match (&m.series, get("Number")) {
        (Some(s), Some(n)) => Some(format!("{s} #{n}")),
        _ => None,
    });
    for role in ["Writer", "Penciller"] {
        if let Some(v) = get(role) {
            m.authors.extend(v.split(',').map(|s| s.trim().to_owned()));
        }
    }
    m.publisher = get("Publisher");
    m.description = get("Summary");
    m.language = get("LanguageISO");
    m.published = get("Year").map(|y| match get("Month") {
        Some(mo) => format!("{y}-{mo:0>2}"),
        None => y,
    });
    for key in ["Genre", "Tags"] {
        if let Some(v) = get(key) {
            m.tags.extend(v.split(',').map(|s| s.trim().to_owned()));
        }
    }
    if let Some(p) = get("PageCount").and_then(|p| p.parse().ok()) {
        m.page_count = Some(p);
    }
}

mod tarball {
    use super::*;

    fn open(path: &Path) -> Result<tar::Archive<BufReader<File>>> {
        let f = File::open(path).map_err(|e| Error::io(path, e))?;
        Ok(tar::Archive::new(BufReader::new(f)))
    }

    fn bad(e: std::io::Error) -> Error {
        Error::corrupt("cbt", e)
    }

    pub fn list(path: &Path) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for entry in open(path)?.entries_with_seek().map_err(bad)? {
            let entry = entry.map_err(bad)?;
            if entry.header().entry_type().is_file() {
                out.push(String::from_utf8_lossy(&entry.path_bytes()).into_owned());
            }
        }
        Ok(out)
    }

    pub fn each(path: &Path, f: &mut dyn FnMut(&str, Vec<u8>) -> Result<()>) -> Result<()> {
        for entry in open(path)?.entries_with_seek().map_err(bad)? {
            let entry = entry.map_err(bad)?;
            if entry.header().entry_type().is_file() {
                let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
                f(&name, read_limited(entry, MAX_FILE).map_err(bad)?)?;
            }
        }
        Ok(())
    }

    pub fn read(path: &Path, name: &str, limit: u64) -> Result<Option<Vec<u8>>> {
        for entry in open(path)?.entries_with_seek().map_err(bad)? {
            let entry = entry.map_err(bad)?;
            if entry.header().entry_type().is_file() && String::from_utf8_lossy(&entry.path_bytes()) == name {
                return read_limited(entry, limit).map(Some).map_err(bad);
            }
        }
        Ok(None)
    }
}

mod sevenz {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::SystemTime;

    use sevenz_rust2::{ArchiveReader, Password};

    use super::*;

    /// Pages kept from the comic being read, at most.
    const MAX_KEPT: u64 = 400 * 1024 * 1024;

    type Pages = Arc<HashMap<String, Vec<u8>>>;
    type Key = (std::path::PathBuf, Option<SystemTime>);
    /// A 7z is usually one long compressed run: reaching a page means undoing
    /// all those before it. So the comic being read is undone once and kept.
    static KEPT: Mutex<Option<(Key, Pages)>> = Mutex::new(None);

    fn open(path: &Path) -> Result<ArchiveReader<File>> {
        ArchiveReader::open(path, Password::empty()).map_err(|e| Error::corrupt("cb7", e))
    }

    pub fn list(path: &Path) -> Result<Vec<String>> {
        let reader = open(path)?;
        Ok(reader.archive().files.iter().filter(|f| !f.is_directory()).map(|f| f.name().replace('\\', "/")).collect())
    }

    pub fn each(path: &Path, f: &mut dyn FnMut(&str, Vec<u8>) -> Result<()>) -> Result<()> {
        let mut failed = None;
        open(path)?
            .for_each_entries(|entry, r| {
                if entry.is_directory() {
                    return Ok(true);
                }
                let bytes = read_limited(r, MAX_FILE)?;
                failed = f(&entry.name().replace('\\', "/"), bytes).err();
                Ok(failed.is_none())
            })
            .map_err(|e| Error::corrupt("cb7", e))?;
        failed.map_or(Ok(()), Err)
    }

    fn first(path: &Path, name: &str, limit: u64) -> Result<Option<Vec<u8>>> {
        let mut found = None;
        open(path)?
            .for_each_entries(|entry, r| {
                if entry.name().replace('\\', "/") == name {
                    found = Some(read_limited(r, limit)?);
                    return Ok(false);
                }
                std::io::copy(r, &mut std::io::sink())?;
                Ok(true)
            })
            .map_err(|e| Error::corrupt("cb7", e))?;
        Ok(found)
    }

    pub fn read(path: &Path, name: &str, limit: u64) -> Result<Option<Vec<u8>>> {
        first(path, name, limit)
    }

    pub fn read_kept(path: &Path, name: &str, limit: u64) -> Result<Option<Vec<u8>>> {
        let key: Key = (path.to_owned(), std::fs::metadata(path).and_then(|m| m.modified()).ok());
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((k, pages)) = kept.as_ref() {
            if *k == key {
                return Ok(pages.get(name).cloned());
            }
        }
        *kept = None;
        let mut reader = open(path)?;
        let size: u64 = reader.archive().files.iter().map(|f| f.size()).sum();
        if size > MAX_KEPT {
            drop(kept);
            return first(path, name, limit);
        }
        let mut pages = HashMap::new();
        reader
            .for_each_entries(|entry, r| {
                if !entry.is_directory() {
                    pages.insert(entry.name().replace('\\', "/"), read_limited(r, limit)?);
                }
                Ok(true)
            })
            .map_err(|e| Error::corrupt("cb7", e))?;
        let pages = Arc::new(pages);
        *kept = Some((key, pages.clone()));
        Ok(pages.get(name).cloned())
    }
}

#[cfg(feature = "cbr")]
mod rar {
    use super::*;

    pub fn list(path: &Path) -> Result<Vec<String>> {
        let archive = unrar::Archive::new(path).open_for_listing().map_err(|e| Error::corrupt("cbr", e))?;
        let mut out = Vec::new();
        for entry in archive {
            let entry = entry.map_err(|e| Error::corrupt("cbr", e))?;
            if entry.is_file() {
                out.push(entry.filename.to_string_lossy().replace('\\', "/"));
            }
        }
        Ok(out)
    }

    pub fn each(path: &Path, f: &mut dyn FnMut(&str, Vec<u8>) -> Result<()>) -> Result<()> {
        let mut archive = unrar::Archive::new(path).open_for_processing().map_err(|e| Error::corrupt("cbr", e))?;
        while let Some(header) = archive.read_header().map_err(|e| Error::corrupt("cbr", e))? {
            if !header.entry().is_file() {
                archive = header.skip().map_err(|e| Error::corrupt("cbr", e))?;
                continue;
            }
            let name = header.entry().filename.to_string_lossy().replace('\\', "/");
            if header.entry().unpacked_size > MAX_FILE {
                return Err(Error::corrupt("cbr", "entry too large"));
            }
            let (data, next) = header.read().map_err(|e| Error::corrupt("cbr", e))?;
            f(&name, data)?;
            archive = next;
        }
        Ok(())
    }

    pub fn read(path: &Path, name: &str, limit: u64) -> Result<Option<Vec<u8>>> {
        let mut archive = unrar::Archive::new(path).open_for_processing().map_err(|e| Error::corrupt("cbr", e))?;
        while let Some(header) = archive.read_header().map_err(|e| Error::corrupt("cbr", e))? {
            let entry_name = header.entry().filename.to_string_lossy().replace('\\', "/");
            if entry_name == name {
                if header.entry().unpacked_size > limit {
                    return Err(Error::corrupt("cbr", "entry too large"));
                }
                let (data, _) = header.read().map_err(|e| Error::corrupt("cbr", e))?;
                return Ok(Some(data));
            }
            archive = header.skip().map_err(|e| Error::corrupt("cbr", e))?;
        }
        Ok(None)
    }
}

#[cfg(not(feature = "cbr"))]
mod rar {
    use super::*;
    pub fn list(_: &Path) -> Result<Vec<String>> {
        Err(Error::UnsupportedFormat("cbr (built without the `cbr` feature)".into()))
    }
    pub fn each(_: &Path, _: &mut dyn FnMut(&str, Vec<u8>) -> Result<()>) -> Result<()> {
        Err(Error::UnsupportedFormat("cbr".into()))
    }
    pub fn read(_: &Path, _: &str, _: u64) -> Result<Option<Vec<u8>>> {
        Err(Error::UnsupportedFormat("cbr".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page that would grow far past any real one when unpacked, and names
    /// that try to leave the archive: refused, without filling the memory.
    #[test]
    fn a_hostile_comic_is_refused() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hostile.cbz");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("../../escape.jpg", options).unwrap();
        zip.write_all(b"\xff\xd8\xff\xe0 not really").unwrap();
        zip.start_file("002.jpg", options).unwrap();
        let mut zeros = vec![0u8; 1024 * 1024];
        zeros[..4].copy_from_slice(b"\xff\xd8\xff\xe0");
        for _ in 0..64 {
            zip.write_all(&zeros).unwrap(); // 64 MB that pack into a few hundred KB
            zeros[..4].fill(0);
        }
        zip.finish().unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() < 2 * 1024 * 1024);
        let pages = list_pages(&path).unwrap();
        let big = pages.iter().position(|p| p == "002.jpg").unwrap();
        assert!(read_page(&path, big).is_err(), "a 64 MB page is not a page");
        // Nothing is ever written next to the comic.
        assert!(!dir.path().parent().unwrap().join("escape.jpg").exists());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn comic_info() {
        let xml = r#"<ComicInfo><Series>Mortadelo</Series><Number>12</Number><Writer>Ibáñez</Writer><Year>1985</Year><Month>3</Month><Genre>Humor, Aventura</Genre></ComicInfo>"#;
        let mut m = Metadata::default();
        parse_comic_info(xml, &mut m);
        assert_eq!(m.title.as_deref(), Some("Mortadelo #12"));
        assert_eq!(m.series_index, Some(12.0));
        assert_eq!(m.published.as_deref(), Some("1985-03"));
        assert_eq!(m.tags, vec!["Humor", "Aventura"]);
    }
}
