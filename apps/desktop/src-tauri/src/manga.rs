//! Manga chapters, kept as comic books: each chapter is asked page by page
//! from the manga engine and saved as one CBZ, with a ComicInfo.xml that
//! names its series and number, in `folder/Series/Series 012 - Name.cbz`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Deserialize;
use serde_json::json;

use crate::free::file_name;
use crate::suwayomi;

/// What the engine says of a chapter and its series.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub name: String,
    pub chapter_number: f64,
    #[serde(default)]
    pub scanlator: Option<String>,
    pub manga: Series,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub title: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub genre: Vec<String>,
    #[serde(default)]
    pub source: Option<SourceName>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceName {
    pub display_name: String,
    pub lang: String,
}

/// "12", "12.5": a chapter's number as people write it.
pub fn number(n: f64) -> String {
    if n < 0.0 {
        String::new()
    } else if n.fract() == 0.0 {
        format!("{n:.0}")
    } else {
        format!("{}", (n * 100.0).round() / 100.0)
    }
}

/// "Chapter" in the source's language: the file says what it is.
fn chapter_word(lang: &str) -> &'static str {
    match lang.split(['-', '_']).next().unwrap_or_default() {
        "es" | "pt" | "gl" => "Capítulo",
        "fr" => "Chapitre",
        "it" => "Capitolo",
        "de" => "Kapitel",
        "ca" => "Capítol",
        _ => "Chapter",
    }
}

/// The name often is only "Chapter 12" or "Cap. 12": the number says it all.
fn says_only_number(name: &str, n: &str) -> bool {
    let rest = name.trim_start_matches(|ch: char| ch.is_alphabetic() || ch == '.' || ch == ' ').trim();
    name.is_empty() || rest == n || rest.trim_start_matches('0') == n
}

/// "Solo Leveling - Capítulo 12", or "… - Capítulo 12 - The Hawk": in the
/// library each chapter says which series it belongs to.
pub fn title(c: &Chapter) -> String {
    let n = number(c.chapter_number);
    let name = c.name.trim();
    let series = c.manga.title.trim();
    let word = chapter_word(c.manga.source.as_ref().map_or("", |s| s.lang.as_str()));
    let chapter = if n.is_empty() {
        name.to_string()
    } else if says_only_number(name, &n) {
        format!("{word} {n}")
    } else {
        format!("{word} {n} - {name}")
    };
    if series.is_empty() { chapter } else { format!("{series} - {chapter}") }
}

/// `folder/Series/Series - Chapter 012 - Name.cbz`: the series and the
/// chapter at a glance, and the zeros keep them in order.
pub fn target(folder: &Path, c: &Chapter) -> PathBuf {
    let series = file_name(&c.manga.title);
    let n = number(c.chapter_number);
    let padded = match n.split_once('.') {
        Some((whole, part)) => format!("{whole:0>3}.{part}"),
        None if !n.is_empty() => format!("{n:0>3}"),
        None => String::new(),
    };
    let word = chapter_word(c.manga.source.as_ref().map_or("", |s| s.lang.as_str()));
    let name = c.name.trim();
    let only_number = says_only_number(name, &n);
    let file = match (padded.is_empty(), only_number) {
        (true, _) => format!("{series} - {name}"),
        (false, true) => format!("{series} - {word} {padded}"),
        (false, false) => format!("{series} - {word} {padded} - {name}"),
    };
    folder.join(&series).join(format!("{}.cbz", file_name(&file)))
}

fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}

pub fn comic_info(c: &Chapter, pages: usize) -> String {
    let m = &c.manga;
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n");
    let mut put = |tag: &str, value: Option<&str>| {
        if let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) {
            x.push_str(&format!("  <{tag}>{}</{tag}>\n", escape(v)));
        }
    };
    put("Title", Some(&title(c)));
    put("Series", Some(&m.title));
    put("Number", Some(&number(c.chapter_number)));
    put("Summary", m.description.as_deref());
    put("Writer", m.author.as_deref());
    put("Penciller", m.artist.as_deref());
    put("Translator", c.scanlator.as_deref());
    put("Genre", Some(&m.genre.join(", ")));
    put("Publisher", m.source.as_ref().map(|s| s.display_name.as_str()));
    put("LanguageISO", m.source.as_ref().map(|s| s.lang.as_str()).filter(|l| *l != "all"));
    put("PageCount", Some(&pages.to_string()));
    put("Manga", Some("Yes"));
    x.push_str("</ComicInfo>\n");
    x
}

/// The picture's own kind, from its first bytes.
fn extension(bytes: &[u8]) -> &'static str {
    match bytes {
        [0xFF, 0xD8, ..] => "jpg",
        [0x89, b'P', b'N', b'G', ..] => "png",
        [b'G', b'I', b'F', ..] => "gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f', ..] => "avif",
        _ => "jpg",
    }
}

pub enum Fail {
    Cancelled,
    /// The site or the engine: worth trying again.
    Cut(String),
    Failed(String),
}

/// Gathers the chapter's pages in `temp` (what came stays if it stops) and
/// then writes the CBZ. Gives where it was saved.
pub fn download(port: u16, chapter_id: i64, folder: &Path, temp: &Path, cancel: &AtomicBool, plan: &dyn Fn(u64), progress: &dyn Fn(u64)) -> Result<PathBuf, Fail> {
    let cut = Fail::Cut;
    let d = suwayomi::query(
        port,
        &json!({
            "query": "mutation ($id: Int!) { fetchChapterPages(input: { chapterId: $id }) { pages chapter { name chapterNumber scanlator manga { title author artist description genre source { displayName lang } } } } }",
            "variables": { "id": chapter_id },
        }),
    )
    .map_err(cut)?;
    let pages: Vec<String> = serde_json::from_value(d["fetchChapterPages"]["pages"].clone()).map_err(|e| Fail::Failed(e.to_string()))?;
    let chapter: Chapter = serde_json::from_value(d["fetchChapterPages"]["chapter"].clone()).map_err(|e| Fail::Failed(e.to_string()))?;
    if pages.is_empty() {
        return Err(Fail::Failed("This chapter has no pages".into()));
    }
    plan(pages.len() as u64);

    fs::create_dir_all(temp).map_err(|e| Fail::Failed(e.to_string()))?;
    let mut files = Vec::with_capacity(pages.len());
    for (i, page) in pages.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Fail::Cancelled);
        }
        let kept = fs::read_dir(temp).ok().and_then(|mut r| r.find_map(|e| e.ok().map(|e| e.path()).filter(|p| p.file_stem().is_some_and(|s| s == format!("{:04}", i + 1).as_str()))));
        let file = match kept {
            Some(f) => f,
            None => {
                let bytes = suwayomi::image(port, page).map_err(cut)?;
                let f = temp.join(format!("{:04}.{}", i + 1, extension(&bytes)));
                fs::write(&f, &bytes).map_err(|e| Fail::Failed(e.to_string()))?;
                f
            }
        };
        files.push(file);
        progress(i as u64 + 1);
    }

    let target = target(folder, &chapter);
    let write = || -> io::Result<()> {
        fs::create_dir_all(target.parent().unwrap_or(folder))?;
        let part = target.with_extension("cbz.part");
        let mut zip = zip::ZipWriter::new(fs::File::create(&part)?);
        // Pictures are packed already: stored, not squeezed again.
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zip.start_file("ComicInfo.xml", zip::write::SimpleFileOptions::default()).map_err(io::Error::other)?;
        zip.write_all(comic_info(&chapter, files.len()).as_bytes())?;
        for f in &files {
            zip.start_file(f.file_name().unwrap_or_default().to_string_lossy(), stored).map_err(io::Error::other)?;
            zip.write_all(&fs::read(f)?)?;
        }
        zip.finish().map_err(io::Error::other)?.sync_all()?;
        fs::rename(&part, &target)
    };
    write().map_err(|e| Fail::Failed(format!("Cannot save the chapter: {e}")))?;
    let _ = fs::remove_dir_all(temp);
    Ok(target)
}

/// Chapters already kept, by the engine's chapter id.
pub fn saved(data_dir: &Path) -> BTreeMap<String, PathBuf> {
    fs::read(data_dir.join("manga-saved.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn remember(data_dir: &Path, chapter_id: &str, path: &Path) -> io::Result<()> {
    let mut all = saved(data_dir);
    all.insert(chapter_id.to_string(), path.to_path_buf());
    write_saved(data_dir, &all)
}

pub fn write_saved(data_dir: &Path, all: &BTreeMap<String, PathBuf>) -> io::Result<()> {
    let file = data_dir.join("manga-saved.json");
    let tmp = file.with_extension("json.new");
    fs::write(&tmp, serde_json::to_vec_pretty(all).map_err(io::Error::other)?)?;
    fs::rename(tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chapter(n: f64, name: &str) -> Chapter {
        Chapter {
            name: name.into(),
            chapter_number: n,
            scanlator: Some("Team <A&B>".into()),
            manga: Series { title: "Berserk: The Black".into(), genre: vec!["Action".into(), "Dark".into()], ..Default::default() },
        }
    }

    #[test]
    fn chapters_are_named_in_order() {
        let f = Path::new("/m");
        assert_eq!(target(f, &chapter(12.0, "Chapter 12")), Path::new("/m/Berserk The Black/Berserk The Black - Chapter 012.cbz"));
        assert_eq!(target(f, &chapter(3.5, "The Hawk")).file_name().unwrap(), "Berserk The Black - Chapter 003.5 - The Hawk.cbz");
        assert_eq!(target(f, &chapter(-1.0, "Extra")).file_name().unwrap(), "Berserk The Black - Extra.cbz");
        assert_eq!(target(f, &chapter(7.0, "")).parent().unwrap(), Path::new("/m/Berserk The Black"));
        let mut es = chapter(1.0, "Cap. 01");
        es.manga.source = Some(SourceName { display_name: "Tinta".into(), lang: "es".into() });
        assert_eq!(target(f, &es).file_name().unwrap(), "Berserk The Black - Capítulo 001.cbz");
    }

    #[test]
    fn comic_info_names_the_series() {
        let x = comic_info(&chapter(3.5, "The Hawk"), 20);
        assert!(x.contains("<Series>Berserk: The Black</Series>"));
        assert!(x.contains("<Number>3.5</Number>"));
        assert!(x.contains("<Title>Berserk: The Black - Chapter 3.5 - The Hawk</Title>"));
        assert!(x.contains("<Translator>Team &lt;A&amp;B&gt;</Translator>"));
        assert!(x.contains("<Genre>Action, Dark</Genre>"));
        assert!(x.contains("<PageCount>20</PageCount>"));
        assert!(!x.contains("<Writer>"));
    }

    #[test]
    fn pictures_know_their_kind() {
        assert_eq!(extension(&[0xFF, 0xD8, 0xFF]), "jpg");
        assert_eq!(extension(b"\x89PNG\r\n"), "png");
        assert_eq!(extension(b"RIFF\0\0\0\0WEBPVP8"), "webp");
    }
}
