//! Audiobooks: an `.m4b` file, or a folder of audio files (one per chapter).
//!
//! They are looked for only in the folders the user picked for audiobooks,
//! so music never ends up among the books. Tags and durations come from
//! `lofty`; the chapters inside an `.m4b` are read here.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use lofty::file::{AudioFile as _, TaggedFileExt as _};
use lofty::picture::PictureType;
use lofty::tag::{Accessor as _, ItemKey, Tag};
use walkdir::WalkDir;

use super::util::{author_from_folder, collapse_ws, natural_cmp};
use super::{Extracted, MAX_COVER_BYTES};
use crate::{AudioBook, AudioChapter, Contributor, Error, Metadata, Result};

/// Files that make up a book together with the others in their folder.
const PARTS: &[&str] = &["mp3", "m4a", "ogg", "oga", "opus", "flac", "aac", "wav"];
/// A chapter index is small; anything bigger is not one.
const MAX_MOOV: u64 = 128 * 1024 * 1024;
const MAX_CHAPTERS: usize = 10_000;

fn extension(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

fn is_whole(path: &Path) -> bool {
    extension(path) == "m4b"
}

pub fn is_audio(path: &Path) -> bool {
    is_whole(path) || PARTS.contains(&extension(path).as_str())
}

/// "CD1", "Disc 02", "disco_3": part of the book in the folder above.
fn is_disc(dir: &Path) -> bool {
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    ["cd", "disco", "disc", "disk", "disque"].iter().any(|p| {
        name.strip_prefix(p).map(|n| n.trim_start_matches([' ', '_', '-', '.'])).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    })
}

fn hidden(entry: &walkdir::DirEntry) -> bool {
    entry.depth() > 0 && entry.file_name().to_str().is_some_and(|n| n.starts_with('.') || n == "__MACOSX")
}

/// An audiobook found on disk: its file or folder, with the total size and
/// the latest change of its files, so adding a chapter counts as a change.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub path: PathBuf,
    pub size: u64,
    pub mtime: i64,
}

/// A book already known, as it is on disk now (None: it is gone).
pub fn found(book: &Path) -> Option<Found> {
    let (mut size, mut mtime) = (0, 0);
    for file in files(book).ok()? {
        let meta = file.metadata().ok()?;
        size += meta.len();
        mtime = mtime.max(seconds(&meta));
    }
    Some(Found { path: book.to_path_buf(), size, mtime })
}

fn seconds(meta: &std::fs::Metadata) -> i64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

/// The audiobooks under a folder. Loose files right in it are a book each.
pub fn find(root: &Path) -> Vec<Found> {
    let mut books: BTreeMap<PathBuf, (u64, i64)> = BTreeMap::new();
    for entry in WalkDir::new(root).follow_links(true).into_iter().filter_entry(|e| !hidden(e)).filter_map(std::result::Result::ok) {
        if !entry.file_type().is_file() || !is_audio(entry.path()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let path = entry.path();
        let dir = path.parent().unwrap_or(root);
        let book = if is_whole(path) || dir == root {
            path
        } else {
            dir.parent().filter(|above| is_disc(dir) && *above != root).unwrap_or(dir)
        };
        let total = books.entry(book.to_path_buf()).or_default();
        total.0 += meta.len();
        total.1 = total.1.max(seconds(&meta));
    }
    books.into_iter().map(|(path, (size, mtime))| Found { path, size, mtime }).collect()
}

/// The files of a book, in listening order.
pub fn files(book: &Path) -> Result<Vec<PathBuf>> {
    if !book.is_dir() {
        return Ok(vec![book.to_path_buf()]);
    }
    let mut out: Vec<PathBuf> = WalkDir::new(book)
        .max_depth(2)
        .follow_links(true)
        .into_iter()
        .filter_entry(|e| !hidden(e) && (e.depth() != 1 || !e.file_type().is_dir() || is_disc(e.path())))
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_type().is_file() && is_audio(e.path()) && !is_whole(e.path()))
        .map(walkdir::DirEntry::into_path)
        .collect();
    if out.is_empty() {
        return Err(Error::NotFound(format!("no audio files in {}", book.display())));
    }
    let name = |p: &Path| p.strip_prefix(book).unwrap_or(p).to_string_lossy().into_owned();
    out.sort_by(|a, b| natural_cmp(&name(a), &name(b)));
    Ok(out)
}

fn open(path: &Path) -> Result<lofty::file::TaggedFile> {
    lofty::probe::Probe::open(path).and_then(|p| p.guess_file_type().map_err(Into::into)).and_then(|p| p.read()).map_err(|e| Error::corrupt("audio", e))
}

fn clean_stem(path: &Path) -> String {
    let name = if path.is_dir() { path.file_name() } else { path.file_stem() };
    collapse_ws(&name.map(|n| n.to_string_lossy().replace('_', " ")).unwrap_or_default())
}

/// "01 - The Storm" → "The Storm": the list is numbered already.
fn without_number(title: &str) -> &str {
    let rest = title.trim_start_matches(|c: char| c.is_ascii_digit());
    let name = rest.trim_start().trim_start_matches(['-', '–', '.', ':', ')']);
    if rest.len() == title.len() || name.len() == rest.trim_start().len() || !name.starts_with(' ') || name.trim().is_empty() {
        return title;
    }
    name.trim()
}

/// Chapters and durations, for the player. Files that cannot be read stay
/// in the list with no duration, so the numbering does not shift.
pub fn describe(book: &Path) -> Result<AudioBook> {
    let files = files(book)?;
    let mut chapters = Vec::new();
    for (file, path) in files.iter().enumerate() {
        let tagged = open(path).ok();
        let seconds = tagged.as_ref().map_or(0.0, |t| t.properties().duration().as_secs_f64());
        let inside = if matches!(extension(path).as_str(), "m4b" | "m4a") { mp4_chapters(path).unwrap_or_default() } else { Vec::new() };
        let inside: Vec<_> = inside.into_iter().filter(|(start, _)| *start < seconds).collect();
        if inside.len() > 1 || (inside.len() == 1 && files.len() == 1) {
            for (i, (start, title)) in inside.iter().enumerate() {
                let end = inside.get(i + 1).map_or(seconds, |next| next.0);
                let title = if title.is_empty() { format!("Chapter {}", i + 1) } else { title.clone() };
                // Anything before the first mark belongs to it.
                let start = if i == 0 { 0.0 } else { *start };
                chapters.push(AudioChapter { title, file, start, seconds: (end - start).max(0.0) });
            }
        } else {
            let title = tagged
                .as_ref()
                .and_then(|t| t.primary_tag().or(t.first_tag()))
                .and_then(|t| t.title().map(|s| collapse_ws(&s)))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| clean_stem(path));
            chapters.push(AudioChapter { title: without_number(&title).to_owned(), file, start: 0.0, seconds });
        }
    }
    let seconds = chapters.iter().map(|c| c.seconds).sum();
    if seconds <= 0.0 {
        return Err(Error::corrupt("audio", "no playable audio"));
    }
    Ok(AudioBook { files: files.len(), chapters, seconds })
}

/// Genres that only say "this is an audiobook".
fn says_nothing(genre: &str) -> bool {
    let g = genre.to_lowercase();
    ["audiobook", "audio book", "audiolibro", "speech", "spoken", "podcast", "hörbuch", "other", "books"].iter().any(|w| g.contains(w))
}

pub fn extract(book: &Path) -> Result<Extracted> {
    let files = files(book)?;
    let tagged = open(&files[0])?;
    let mut m = Metadata { format_version: Some(extension(&files[0]).to_uppercase()), ..Default::default() };
    let mut cover = None;
    if let Some(tag) = tagged.primary_tag().or(tagged.first_tag()) {
        fill_from_tag(&mut m, tag, files.len() > 1 || book.is_dir());
        let picture = tag.pictures().iter().find(|p| p.pic_type() == PictureType::CoverFront).or(tag.pictures().first());
        cover = picture.map(|p| p.data().to_vec()).filter(|d| !d.is_empty() && (d.len() as u64) <= MAX_COVER_BYTES);
    }
    fill_from_names(&mut m, book);
    Ok(Extracted { metadata: m, cover: cover.or_else(|| cover_in_folder(if book.is_dir() { book } else { book.parent()? })) })
}

/// What the names say, for what the tags do not.
pub fn fill_from_names(m: &mut Metadata, book: &Path) {
    if m.title.is_none() {
        m.title = Some(clean_stem(book));
    }
    if m.authors.is_empty() {
        m.authors.extend(author_from_folder(book));
    }
}

fn fill_from_tag(m: &mut Metadata, tag: &Tag, in_parts: bool) {
    let text = |key: ItemKey| tag.get_string(key).map(collapse_ws).filter(|s| !s.is_empty());
    let album = text(ItemKey::AlbumTitle);
    // A file's title is its chapter's when the book comes in parts.
    m.title = if in_parts { album } else { album.or_else(|| text(ItemKey::TrackTitle)) };
    m.authors.extend(text(ItemKey::AlbumArtist).or_else(|| text(ItemKey::TrackArtist)));
    // By convention the narrator goes in "composer".
    if let Some(name) = text(ItemKey::Composer).filter(|n| !m.authors.contains(n)) {
        m.contributors.push(Contributor { name, role: "nrt".into() });
    }
    m.publisher = text(ItemKey::Publisher).or_else(|| text(ItemKey::Label));
    m.description = text(ItemKey::PodcastDescription).or_else(|| text(ItemKey::Description));
    m.published = text(ItemKey::RecordingDate).or_else(|| text(ItemKey::Year)).map(|d| d.chars().take(10).collect());
    m.series = text(ItemKey::Movement);
    m.series_index = m.series.as_ref().and(text(ItemKey::MovementNumber)).and_then(|n| n.parse().ok());
    m.tags = text(ItemKey::Genre).into_iter().flat_map(|g| g.split([';', '/', ',']).map(collapse_ws).collect::<Vec<_>>()).filter(|g| !says_nothing(g)).collect();
}

/// "cover.jpg", "folder.png"… or the only picture there is.
fn cover_in_folder(dir: &Path) -> Option<Vec<u8>> {
    let mut images: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| matches!(extension(p).as_str(), "jpg" | "jpeg" | "png" | "webp") && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
        .collect();
    images.sort();
    let named = images.iter().find(|p| ["cover", "folder", "front", "portada"].contains(&clean_stem(p).to_lowercase().as_str()));
    let image = named.or(if images.len() == 1 { images.first() } else { None })?;
    let size = std::fs::metadata(image).ok()?.len();
    (size <= MAX_COVER_BYTES).then(|| std::fs::read(image).ok()).flatten()
}

// ── Chapters inside an MP4 (.m4b) ────────────────────────────────────────

/// The boxes of a slice, as (type, contents). Stops at anything odd.
fn boxes(data: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let mut rest = data;
    std::iter::from_fn(move || {
        let size = u32_at(rest, 0)? as usize;
        let kind = rest.get(4..8)?;
        let (header, size) = match size {
            0 => (8, rest.len()),
            1 => (16, usize::try_from(u64_at(rest, 8)?).ok()?),
            n => (8, n),
        };
        let body = rest.get(header..size)?;
        rest = &rest[size..];
        Some((kind, body))
    })
}

fn child<'a>(data: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(data, |d, want| boxes(d).find(|(kind, _)| kind == *want).map(|(_, body)| body))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u64_at(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(d.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

/// The entries of a table box: a count at `count_at`, then `width` u32s each.
fn table(d: &[u8], count_at: usize, width: usize) -> impl Iterator<Item = Vec<u32>> + '_ {
    let count = u32_at(d, count_at).unwrap_or(0) as usize;
    d.get(count_at + 4..).unwrap_or(&[]).chunks_exact(width * 4).take(count).map(|e| e.chunks_exact(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])).collect())
}

/// Chapters as (start in seconds, title), in order.
fn mp4_chapters(path: &Path) -> Option<Vec<(f64, String)>> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut at = 0u64;
    let moov = loop {
        if at + 8 > len {
            return None;
        }
        let mut head = [0u8; 16];
        file.seek(SeekFrom::Start(at)).ok()?;
        let n = file.read(&mut head).ok()?;
        let (header, size) = match u32_at(&head[..n], 0)? {
            0 => (8, len - at),
            1 => (16, u64_at(&head[..n], 8)?),
            s => (8, u64::from(s)),
        };
        if size < header {
            return None;
        }
        if &head[4..8] == b"moov" {
            if size > MAX_MOOV {
                return None;
            }
            let mut moov = Vec::new();
            file.seek(SeekFrom::Start(at + header)).ok()?;
            (&mut file).take(size - header).read_to_end(&mut moov).ok()?;
            break moov;
        }
        at = at.checked_add(size)?;
    };
    quicktime_chapters(&moov, &mut file).filter(|c| !c.is_empty()).or_else(|| nero_chapters(&moov)).map(|mut c| {
        c.truncate(MAX_CHAPTERS);
        c
    })
}

/// A text track that the sound track points to (Apple's way).
fn quicktime_chapters(moov: &[u8], file: &mut File) -> Option<Vec<(f64, String)>> {
    let tracks: Vec<&[u8]> = boxes(moov).filter(|(kind, _)| kind == b"trak").map(|(_, t)| t).collect();
    let wanted: Vec<u32> = tracks
        .iter()
        .filter_map(|t| child(t, &[b"tref", b"chap"]))
        .flat_map(|ids| ids.chunks_exact(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])))
        .collect();
    let track = tracks.iter().find(|t| {
        let id = child(t, &[b"tkhd"]).and_then(|h| u32_at(h, if h.first() == Some(&1) { 20 } else { 12 }));
        let text = child(t, &[b"mdia", b"hdlr"]).and_then(|h| h.get(8..12)).is_some_and(|k| k == b"text" || k == b"sbtl");
        text && id.is_some_and(|id| wanted.contains(&id))
    })?;
    let mdhd = child(track, &[b"mdia", b"mdhd"])?;
    let scale = f64::from(u32_at(mdhd, if mdhd.first() == Some(&1) { 20 } else { 12 })?.max(1));
    let stbl = child(track, &[b"mdia", b"minf", b"stbl"])?;

    let stsz = child(stbl, &[b"stsz"])?;
    let (same, count) = (u32_at(stsz, 4)?, (u32_at(stsz, 8)? as usize).min(MAX_CHAPTERS));
    let sizes: Vec<u32> = if same > 0 { vec![same; count] } else { table(stsz, 8, 1).take(count).map(|e| e[0]).collect() };
    let chunks: Vec<u64> = match child(stbl, &[b"stco"]) {
        Some(d) => table(d, 4, 1).map(|e| u64::from(e[0])).collect(),
        None => table(child(stbl, &[b"co64"])?, 4, 2).map(|e| u64::from(e[0]) << 32 | u64::from(e[1])).collect(),
    };
    // Where each sample is: runs of chunks with the same number of samples.
    let runs: Vec<Vec<u32>> = table(child(stbl, &[b"stsc"])?, 4, 3).collect();
    let mut offsets = Vec::with_capacity(sizes.len());
    for (i, &chunk) in chunks.iter().enumerate() {
        let per_chunk = runs.iter().take_while(|r| r[0] as usize <= i + 1).last().map_or(0, |r| r[1]);
        let mut offset = chunk;
        for _ in 0..per_chunk {
            let Some(&size) = sizes.get(offsets.len()) else { break };
            offsets.push(offset);
            offset = offset.checked_add(u64::from(size))?;
        }
    }
    let lengths = table(child(stbl, &[b"stts"])?, 4, 2).flat_map(|e| std::iter::repeat_n(e[1], (e[0] as usize).min(MAX_CHAPTERS)));

    let mut out = Vec::new();
    let mut start = 0u64;
    for ((offset, size), length) in offsets.into_iter().zip(sizes).zip(lengths) {
        let mut sample = Vec::new();
        file.seek(SeekFrom::Start(offset)).ok()?;
        file.take(u64::from(size.min(4096))).read_to_end(&mut sample).ok()?;
        out.push((start as f64 / scale, chapter_text(&sample)));
        start += u64::from(length);
    }
    Some(out)
}

/// A text sample: its length, then UTF-8 or (with a mark) UTF-16.
fn chapter_text(sample: &[u8]) -> String {
    let Some(len) = sample.get(..2).map(|b| usize::from(u16::from_be_bytes([b[0], b[1]]))) else { return String::new() };
    let text = &sample[2..(2 + len).min(sample.len())];
    let utf16 = |read: fn([u8; 2]) -> u16| String::from_utf16_lossy(&text[2..].chunks_exact(2).map(|b| read([b[0], b[1]])).collect::<Vec<_>>());
    let text = match text {
        [0xfe, 0xff, ..] => utf16(u16::from_be_bytes),
        [0xff, 0xfe, ..] => utf16(u16::from_le_bytes),
        _ => String::from_utf8_lossy(text).into_owned(),
    };
    collapse_ws(&text)
}

/// A list in the file's user data (Nero's way, also written by ffmpeg).
fn nero_chapters(moov: &[u8]) -> Option<Vec<(f64, String)>> {
    let chpl = child(moov, &[b"udta", b"chpl"])?;
    let mut at = if chpl.first()? == &0 { 4 } else { 8 };
    let count = usize::from(*chpl.get(at)?);
    at += 1;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let start = u64_at(chpl, at)? as f64 / 10_000_000.0;
        let len = usize::from(*chpl.get(at + 8)?);
        let title = chpl.get(at + 9..at + 9 + len)?;
        out.push((start, collapse_ws(&String::from_utf8_lossy(title))));
        at += 9 + len;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mp4_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        [&(body.len() as u32 + 8).to_be_bytes()[..], kind, body].concat()
    }

    #[test]
    fn books_are_files_or_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for (f, bytes) in [
            ("Loose.mp3", 1),
            ("Ana Paz/Whole.m4b", 2),
            ("Ana Paz/Tales/02.mp3", 3),
            ("Ana Paz/Tales/10.mp3", 4),
            ("Ana Paz/Tales/cover.jpg", 100),
            ("Ana Paz/Tales/.hidden.mp3", 100),
            ("Long/CD1/01.mp3", 5),
            ("Long/Disc 2/01.mp3", 6),
            ("CD3/01.mp3", 7),
            (".trash/x.mp3", 100),
            ("notes.epub", 100),
        ] {
            let path = root.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![0u8; bytes]).unwrap();
        }
        let found: Vec<(String, u64)> =
            find(root).into_iter().map(|b| (b.path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), b.size)).collect();
        let expected = [("Ana Paz/Tales", 7), ("Ana Paz/Whole.m4b", 2), ("CD3", 7), ("Long", 11), ("Loose.mp3", 1)];
        assert_eq!(found, expected.map(|(p, s)| (p.to_owned(), s)));

        let names = |book: &str| -> Vec<String> {
            files(&root.join(book)).unwrap().iter().map(|p| p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")).collect()
        };
        assert_eq!(names("Ana Paz/Tales"), ["Ana Paz/Tales/02.mp3", "Ana Paz/Tales/10.mp3"]);
        assert_eq!(names("Long"), ["Long/CD1/01.mp3", "Long/Disc 2/01.mp3"]);
        assert_eq!(names("Loose.mp3"), ["Loose.mp3"]);
        assert!(files(&root.join("Ana Paz")).is_err(), "only other books in it");
    }

    #[test]
    fn track_numbers_are_not_part_of_the_title() {
        for (title, clean) in [
            ("01 - Capítulo 1", "Capítulo 1"),
            ("3. The Storm", "The Storm"),
            ("12 – Fin", "Fin"),
            ("1984", "1984"),
            ("20 Years After", "20 Years After"),
            ("3.5 stars", "3.5 stars"),
            ("07 - ", "07 - "),
            ("Prologue", "Prologue"),
        ] {
            assert_eq!(without_number(title), clean);
        }
    }

    #[test]
    fn nero_chapter_lists() {
        let mut body = vec![1, 0, 0, 0, 0, 0, 0, 0, 2];
        for (start, title) in [(0u64, "Uno"), (90, "Dos")] {
            body.extend((start * 10_000_000).to_be_bytes());
            body.push(title.len() as u8);
            body.extend(title.as_bytes());
        }
        let moov = mp4_box(b"udta", &mp4_box(b"chpl", &body));
        assert_eq!(nero_chapters(&moov).unwrap(), [(0.0, "Uno".into()), (90.0, "Dos".into())]);
        // Cut short: no list, no panic.
        assert!(nero_chapters(&mp4_box(b"udta", &mp4_box(b"chpl", &body[..15]))).is_none());
    }

    #[test]
    fn chapter_names_in_either_encoding() {
        assert_eq!(chapter_text(b"\x00\x04Cap1encd"), "Cap1");
        assert_eq!(chapter_text(&[0, 6, 0xfe, 0xff, 0, b'A', 0, 0xf1]), "Añ");
        assert_eq!(chapter_text(&[0, 200, b'x']), "x");
        assert_eq!(chapter_text(&[7]), "");
    }

    #[test]
    fn broken_files_never_panic() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("bad.m4b");
        for bytes in [
            b"".to_vec(),
            b"not audio at all".to_vec(),
            mp4_box(b"moov", &mp4_box(b"trak", &[0xff; 40])),
            [&[0, 0, 0, 1][..], b"moov", &[0xff; 8]].concat(),
            [&[0, 0, 0, 0][..], b"moov", &[0; 3]].concat(),
        ] {
            std::fs::write(&path, bytes).unwrap();
            assert!(describe(&path).is_err());
            assert!(extract(&path).is_err());
            assert!(mp4_chapters(&path).is_none());
        }
    }
}
