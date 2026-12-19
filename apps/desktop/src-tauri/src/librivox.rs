//! LibriVox audiobooks, from its collection at the Internet Archive, where
//! the recordings are kept. LibriVox's own API only finds exact beginnings of
//! titles; the Archive searches titles and authors.

use std::time::Duration;

use serde_json::Value;

use crate::free::{language, FreeBook, FreeDetails, FreePage, Part, Search, Sort, Topic};
use crate::online::{strings, text, Http, NetError, MAX_COVER_BYTES};
use crate::openlibrary::iso639_1;

const SITE: &str = "https://archive.org";
pub const NAME: &str = "LibriVox";
const COLLECTION: &str = "librivoxaudio";
const PAGE: u32 = 25;

pub struct Client {
    pub http: Http,
    /// Apart, so that covers never make a search or a download wait.
    covers: Http,
}

impl Client {
    pub fn new() -> Self {
        Self { http: Http::new(NAME, Duration::from_millis(500)), covers: Http::new(NAME, Duration::from_millis(200)) }
    }

    pub fn search(&self, words: &[String], search: &Search) -> Result<FreePage, NetError> {
        let (rows, page) = (PAGE.to_string(), (search.page + 1).to_string());
        let q = query(words, &search.language, search.topic);
        let sort = match search.sort {
            Sort::Popular => "downloads desc",
            Sort::Newest => "publicdate desc",
            Sort::Title => "titleSorter asc",
        };
        let mut params = vec![("q", q.as_str()), ("sort[]", sort), ("rows", &rows), ("page", &page), ("output", "json")];
        params.extend(["identifier", "title", "creator", "language", "runtime"].map(|f| ("fl[]", f)));
        Ok(parse_search(&self.http.get_json(&format!("{SITE}/advancedsearch.php"), &params)?))
    }

    pub fn details(&self, id: &str) -> Result<FreeDetails, NetError> {
        check(id)?;
        parse_details(&self.http.get_json(&format!("{SITE}/metadata/{id}"), &[])?, id)
    }

    pub fn cover(&self, id: &str) -> Result<Vec<u8>, NetError> {
        check(id)?;
        self.covers.get(&format!("{SITE}/services/img/{id}"), &[], MAX_COVER_BYTES)
    }
}

fn check(id: &str) -> Result<(), NetError> {
    let ok = (1..=120).contains(&id.len()) && !id.starts_with('.') && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if ok { Ok(()) } else { Err(NetError::Invalid(NAME, format!("not a recording: {id}"))) }
}

/// Every word must be in the title or the author. Words come already clean.
fn query(words: &[String], lang: &str, topic: Option<Topic>) -> String {
    let mut q = format!("collection:{COLLECTION} AND mediatype:audio");
    for w in words {
        q += &format!(" AND (title:{w} OR creator:{w})");
    }
    if let Some(t) = topic {
        // Volunteers write the subjects in English or in the book's language.
        let subjects = match t {
            Topic::Adventure => "adventure OR aventuras",
            Topic::Mystery => "mystery OR detective OR misterio",
            Topic::Horror => "horror OR terror",
            Topic::Scifi => "\"science fiction\" OR \"ciencia ficción\"",
            Topic::Fantasy => "fantasy OR fantasía",
            Topic::Romance => "romance OR love OR amor",
            Topic::Humor => "humor OR humour OR comedy",
            Topic::Stories => "\"short stories\" OR cuentos",
            Topic::Children => "children OR infantil OR fábulas",
            Topic::Poetry => "poetry OR poesía OR poemas",
            Topic::Drama => "drama OR play OR teatro",
            Topic::History => "history OR historia",
            Topic::Philosophy => "philosophy OR filosofía",
        };
        q += &format!(" AND subject:({subjects})");
    }
    if let Some((_, code, name)) = language(lang) {
        q += &format!(" AND language:({code} OR {name})");
    }
    q
}

/// A text, or the first of a list of them: the Archive uses both.
fn one(v: &Value) -> Option<String> {
    text(v).or_else(|| text(&v[0]))
}

fn all(v: &Value) -> Vec<String> {
    text(v).map(|t| vec![t]).unwrap_or_else(|| strings(v, 8))
}

/// "7:12:53", "04:16" or "256.94" in seconds.
fn seconds(v: &str) -> Option<u64> {
    v.split(':').try_fold(0.0, |t, p| Some(t * 60.0 + p.trim().parse::<f64>().ok()?)).filter(|t| t.is_finite() && *t > 0.0).map(|t| t as u64)
}

fn language_code(v: &Value) -> Option<String> {
    let l = one(v)?.to_lowercase();
    Some(if l == "english" { "en".into() } else if l == "spanish" { "es".into() } else { iso639_1(&l) })
}

fn parse_search(v: &Value) -> FreePage {
    let r = &v["response"];
    let docs = r["docs"].as_array().map(Vec::as_slice).unwrap_or_default();
    let items = docs
        .iter()
        .filter_map(|d| {
            let id = text(&d["identifier"])?;
            check(&id).ok()?;
            let duration = one(&d["runtime"]).and_then(|t| seconds(&t));
            Some(FreeBook { id, title: one(&d["title"])?, authors: all(&d["creator"]), language: language_code(&d["language"]), duration })
        })
        .collect();
    let more = r["start"].as_u64().unwrap_or(0) + (docs.len() as u64) < r["numFound"].as_u64().unwrap_or(0);
    FreePage { items, more }
}

fn parse_details(v: &Value, id: &str) -> Result<FreeDetails, NetError> {
    let m = &v["metadata"];
    // The Archive has much more than LibriVox; only LibriVox is offered here.
    if !all(&m["collection"]).iter().any(|c| c == COLLECTION) {
        return Err(NetError::Http(NAME, 404));
    }
    let files = v["files"].as_array().map(Vec::as_slice).unwrap_or_default();
    // Each chapter comes in several qualities. 64 kbps is what LibriVox
    // itself offers as the download: clear for a voice, and half the size.
    let chapters = ["64Kbps MP3", "128Kbps MP3", "VBR MP3"]
        .iter()
        .map(|format| {
            let mut found: Vec<(u64, Part)> = files
                .iter()
                .filter(|f| f["format"] == **format)
                .filter_map(|f| {
                    let name = text(&f["name"])?;
                    let track = text(&f["track"]).and_then(|t| t.split('/').next()?.parse().ok()).unwrap_or(u64::MAX);
                    let size = text(&f["size"]).and_then(|s| s.parse().ok()).unwrap_or(0);
                    Some((track, Part { url: format!("{SITE}/download/{id}/{}", encode(&name)), name, size }))
                })
                .collect();
            found.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
            found.into_iter().map(|(_, p)| p).collect::<Vec<_>>()
        })
        .find(|c| !c.is_empty())
        .unwrap_or_default();

    // The text ends with the same paragraphs of links in every recording.
    let description = one(&m["description"]).map(|d| match d.find("For further information") {
        Some(end) => d[..end].to_owned(),
        None => d,
    });
    let rights = one(&m["licenseurl"]).map(|l| if l.contains("publicdomain") { "Public domain".into() } else { l });
    Ok(FreeDetails {
        id: id.into(),
        title: one(&m["title"]).ok_or(NetError::Invalid(NAME, "a recording without a title".into()))?,
        authors: all(&m["creator"]),
        description,
        languages: language_code(&m["language"]).into_iter().collect(),
        rights,
        url: format!("{SITE}/details/{id}"),
        size: chapters.iter().map(|c| c.size).sum(),
        parts: chapters.len(),
        files: chapters,
        ..Default::default()
    })
}

fn encode(name: &str) -> String {
    name.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"._-/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn searches_and_results() {
        assert_eq!(
            query(&["galdós".into(), "miau".into()], "es", None),
            "collection:librivoxaudio AND mediatype:audio AND (title:galdós OR creator:galdós) AND (title:miau OR creator:miau) AND language:(spa OR Spanish)"
        );
        assert!(query(&[], "", Some(Topic::Scifi)).ends_with(" AND subject:(\"science fiction\" OR \"ciencia ficción\")"));
        let page = parse_search(&json!({ "response": { "numFound": 51, "start": 0, "docs": [
            { "identifier": "gerona_1105_librivox", "title": "Gerona", "creator": "Benito Pérez Galdós", "language": "spa", "runtime": "6:40:51" },
            { "identifier": "duo", "title": ["Duo"], "creator": ["A", "B"], "language": ["English"] },
            { "identifier": "../x", "title": "Bad" }
        ]}}));
        assert!(page.more);
        assert_eq!(page.items.len(), 2);
        assert_eq!((page.items[0].duration, page.items[0].language.as_deref()), (Some(24051), Some("es")));
        assert_eq!((page.items[1].authors.len(), page.items[1].language.as_deref()), (2, Some("en")));
        assert!(parse_search(&json!({ "error": "x" })).items.is_empty());
    }

    #[test]
    fn details_list_the_chapters_in_order() {
        let file = |name: &str, format: &str, track: &str, size: &str| json!({ "name": name, "format": format, "track": track, "size": size });
        let item = |collection: &str| json!({
            "metadata": { "title": "Theros", "creator": "Galdós", "collection": [collection], "language": "spa",
                "licenseurl": "http://creativecommons.org/publicdomain/mark/1.0/", "description": "A trip. For further information, go to…" },
            "files": [file("b 64kb.mp3", "64Kbps MP3", "10", "20"), file("a_64kb.mp3", "64Kbps MP3", "2/10", "10"), file("a.mp3", "VBR MP3", "2", "99")]
        });
        let d = parse_details(&item("librivoxaudio"), "theros").unwrap();
        assert_eq!((d.parts, d.size, d.rights.as_deref()), (2, 30, Some("Public domain")));
        assert_eq!(d.files[0].name, "a_64kb.mp3");
        assert_eq!(d.files[1].url, "https://archive.org/download/theros/b%2064kb.mp3");
        assert_eq!(d.description.as_deref(), Some("A trip. "));
        assert!(parse_details(&item("other"), "theros").is_err());
        assert!(parse_details(&json!([]), "theros").is_err());
    }
}
