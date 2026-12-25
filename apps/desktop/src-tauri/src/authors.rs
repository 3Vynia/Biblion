//! Who an author is: a photo and a short biography, for the author's page.
//! Wikidata finds the person (only people who write, draw or translate
//! count), Wikipedia gives the summary in the user's language when it has
//! one, and Wikimedia Commons the photo with its author and licence, which
//! the page shows. Only the author's name is sent, and only when the user
//! turned it on. What is found is kept on disk, so a page opens offline and
//! nothing is asked twice.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::online::{Http, NetError, MAX_COVER_BYTES};

pub const NAME: &str = "Wikipedia";
const WIKIDATA: &str = "https://www.wikidata.org/w/api.php";
const COMMONS: &str = "https://commons.wikimedia.org/w/api.php";

/// Jobs that make someone the author of a book.
const WRITERS: &[&str] = &[
    "Q36180", "Q6625963", "Q49757", "Q191633", "Q4853732", "Q482980", "Q214917", "Q715301", "Q1114448", "Q28389", "Q11774202",
    "Q333634", "Q1930187", "Q18814623", "Q4263842", "Q18844224", "Q3589290", "Q1607826", "Q12144794", "Q10297252",
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AuthorInfo {
    /// The name as Wikidata writes it.
    pub name: String,
    /// One line: "Russian novelist".
    pub tagline: Option<String>,
    pub born: Option<i32>,
    pub died: Option<i32>,
    pub birthplace: Option<String>,
    pub country: Option<String>,
    pub summary: Option<String>,
    /// The Wikipedia article, to read the rest.
    pub article: Option<String>,
    pub photo: bool,
    pub photo_author: Option<String>,
    pub photo_licence: Option<String>,
    /// The photo's page on Commons, which says how it may be used.
    pub photo_page: Option<String>,
    pub wikidata: String,
}

/// What is kept: the person, or that nobody was found.
#[derive(Serialize, Deserialize)]
struct Kept {
    found: Option<AuthorInfo>,
}

pub struct Client {
    http: Http,
    dir: PathBuf,
}

impl Client {
    pub fn new(data_dir: &Path) -> Self {
        Self { http: Http::new(NAME, Duration::from_millis(150)), dir: data_dir.join("authors") }
    }

    fn stem(&self, name: &str, lang: &str) -> PathBuf {
        // FNV-1a: a stable file name for any name, in any script.
        let mut h: u64 = 0xcbf29ce484222325;
        for b in format!("{}|{lang}", name.trim().to_lowercase()).bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        self.dir.join(format!("{h:016x}"))
    }

    /// What was found before, if it was asked before.
    pub fn kept(&self, name: &str, lang: &str) -> Option<Option<AuthorInfo>> {
        let bytes = std::fs::read(self.stem(name, lang).with_extension("json")).ok()?;
        serde_json::from_slice::<Kept>(&bytes).ok().map(|k| k.found)
    }

    fn keep(&self, name: &str, lang: &str, found: Option<AuthorInfo>, photo: Option<&[u8]>) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let stem = self.stem(name, lang);
        match photo {
            Some(bytes) => std::fs::write(stem.with_extension("img"), bytes)?,
            None => _ = std::fs::remove_file(stem.with_extension("img")),
        }
        std::fs::write(stem.with_extension("json"), serde_json::to_vec(&Kept { found }).unwrap_or_default())
    }

    pub fn photo(&self, name: &str, lang: &str) -> Option<Vec<u8>> {
        std::fs::read(self.stem(name, lang).with_extension("img")).ok()
    }

    /// Remembers that the person found is not this author.
    pub fn not_this(&self, name: &str, lang: &str) -> std::io::Result<()> {
        self.keep(name, lang, None, None)
    }

    /// Kept answer, or asks the internet once.
    pub fn info(&self, name: &str, lang: &str) -> Result<Option<AuthorInfo>, NetError> {
        if let Some(kept) = self.kept(name, lang) {
            return Ok(kept);
        }
        let (found, photo) = match self.find(name, lang)? {
            Some((info, photo)) => (Some(info), photo),
            None => (None, None),
        };
        let _ = self.keep(name, lang, found.clone(), photo.as_deref());
        Ok(found)
    }

    fn find(&self, name: &str, lang: &str) -> Result<Option<(AuthorInfo, Option<Vec<u8>>)>, NetError> {
        let found = self.http.get_json(WIKIDATA, &[("action", "wbsearchentities"), ("search", name), ("language", lang), ("uselang", lang), ("type", "item"), ("limit", "8"), ("format", "json")])?;
        let ids: Vec<&str> = found["search"].as_array().into_iter().flatten().filter_map(|s| s["id"].as_str()).collect();
        if ids.is_empty() {
            return Ok(None);
        }
        let langs = format!("{lang}|en");
        let people = self.http.get_json(WIKIDATA, &[("action", "wbgetentities"), ("ids", &ids.join("|")), ("props", "claims|sitelinks|descriptions|labels"), ("languages", &langs), ("format", "json")])?;
        let Some(person) = best(&people["entities"], &ids) else { return Ok(None) };

        let mut info = AuthorInfo {
            name: label(person, lang).unwrap_or(name).to_string(),
            tagline: in_lang(&person["descriptions"], lang).map(capital),
            born: year(person, "P569"),
            died: year(person, "P570"),
            wikidata: person["id"].as_str().unwrap_or_default().to_string(),
            ..Default::default()
        };

        let places: Vec<&str> = [claim(person, "P19"), claim(person, "P27")].into_iter().flatten().collect();
        if !places.is_empty() {
            if let Ok(named) = self.http.get_json(WIKIDATA, &[("action", "wbgetentities"), ("ids", &places.join("|")), ("props", "labels"), ("languages", &langs), ("format", "json")]) {
                let name_of = |id: Option<&str>| id.and_then(|id| label(&named["entities"][id], lang)).map(str::to_string);
                info.birthplace = name_of(claim(person, "P19"));
                info.country = name_of(claim(person, "P27"));
            }
        }

        let site = [lang, "en"].into_iter().find_map(|l| person["sitelinks"][format!("{l}wiki")]["title"].as_str().map(|t| (l, t)));
        if let Some((l, title)) = site {
            let api = format!("https://{l}.wikipedia.org/w/api.php");
            if let Ok(page) = self.http.get_json(&api, &[("action", "query"), ("prop", "extracts"), ("exintro", "1"), ("explaintext", "1"), ("redirects", "1"), ("titles", title), ("format", "json")]) {
                let text = page["query"]["pages"].as_object().and_then(|p| p.values().next()).and_then(|p| p["extract"].as_str()).map(tidy);
                info.summary = text.filter(|t| !t.is_empty());
            }
            info.article = Some(format!("https://{l}.wikipedia.org/wiki/{}", title.replace(' ', "_")));
        }

        let mut photo = None;
        if let Some(file) = person["claims"]["P18"][0]["mainsnak"]["datavalue"]["value"].as_str() {
            if let Ok(meta) = self.http.get_json(COMMONS, &[("action", "query"), ("titles", &format!("File:{file}")), ("prop", "imageinfo"), ("iiprop", "url|extmetadata"), ("iiurlwidth", "640"), ("format", "json")]) {
                let image = meta["query"]["pages"].as_object().and_then(|p| p.values().next()).map(|p| &p["imageinfo"][0]);
                if let Some(image) = image {
                    let bytes = image["thumburl"].as_str().and_then(|url| self.http.get(url, &[], MAX_COVER_BYTES).ok());
                    if let Some(bytes) = bytes.filter(|b| is_image(b)) {
                        info.photo = true;
                        info.photo_author = image["extmetadata"]["Artist"]["value"].as_str().map(tidy).filter(|a| !a.is_empty());
                        info.photo_licence = image["extmetadata"]["LicenseShortName"]["value"].as_str().map(str::to_string);
                        info.photo_page = image["descriptionurl"].as_str().map(str::to_string);
                        photo = Some(bytes);
                    }
                }
            }
        }
        Ok(Some((info, photo)))
    }
}

/// The person among the matches: someone who writes, then the best known.
fn best<'a>(entities: &'a Value, ids: &[&str]) -> Option<&'a Value> {
    let claims = |e: &'a Value, p: &str| e["claims"][p].as_array().into_iter().flatten().filter_map(|c| c["mainsnak"]["datavalue"]["value"]["id"].as_str());
    ids.iter()
        .map(|id| &entities[*id])
        .filter(|e| claims(e, "P31").any(|c| c == "Q5"))
        .filter(|e| claims(e, "P106").any(|c| WRITERS.contains(&c)))
        .max_by_key(|e| e["sitelinks"].as_object().map_or(0, |s| s.len()))
}

fn in_lang<'a>(v: &'a Value, lang: &str) -> Option<&'a str> {
    v[lang]["value"].as_str().or_else(|| v["en"]["value"].as_str())
}

fn label<'a>(e: &'a Value, lang: &str) -> Option<&'a str> {
    in_lang(&e["labels"], lang)
}

fn claim<'a>(e: &'a Value, p: &str) -> Option<&'a str> {
    e["claims"][p][0]["mainsnak"]["datavalue"]["value"]["id"].as_str()
}

/// "+1828-09-09T00:00:00Z" is 1828; years before Christ are negative.
fn year(e: &Value, p: &str) -> Option<i32> {
    let time = e["claims"][p][0]["mainsnak"]["datavalue"]["value"]["time"].as_str()?;
    let (sign, rest) = time.split_at(1);
    let y: i32 = rest.split('-').next()?.parse().ok()?;
    Some(if sign == "-" { -y } else { y })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Plain text: no tags, no empty lines, at most a few paragraphs.
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for ch in s.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    let out = out.replace('\u{200b}', "").replace("&amp;", "&").replace("&nbsp;", " ").replace("&quot;", "\"").replace("&#039;", "'");
    out.lines().map(str::trim).filter(|l| !l.is_empty()).take(4).collect::<Vec<_>>().join("\n\n")
}

fn is_image(b: &[u8]) -> bool {
    b.starts_with(&[0xFF, 0xD8, 0xFF]) || b.starts_with(b"\x89PNG") || (b.len() > 12 && &b[8..12] == b"WEBP")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn person(id: &str, jobs: &[&str], links: usize) -> Value {
        let sitelinks: serde_json::Map<String, Value> = (0..links).map(|i| (format!("w{i}"), json!({}))).collect();
        json!({ "id": id, "claims": {
            "P31": [{ "mainsnak": { "datavalue": { "value": { "id": "Q5" } } } }],
            "P106": jobs.iter().map(|j| json!({ "mainsnak": { "datavalue": { "value": { "id": j } } } })).collect::<Vec<_>>(),
        }, "sitelinks": sitelinks })
    }

    #[test]
    fn the_writer_wins_over_a_more_famous_namesake() {
        let entities = json!({ "Q1": person("Q1", &["Q82955"], 90), "Q2": person("Q2", &["Q6625963"], 40), "Q3": person("Q3", &["Q36180"], 10) });
        assert_eq!(best(&entities, &["Q1", "Q2", "Q3"]).unwrap()["id"], "Q2");
        let nobody = json!({ "Q1": person("Q1", &["Q82955"], 90) });
        assert!(best(&nobody, &["Q1"]).is_none());
    }

    #[test]
    fn years_and_text_come_out_plain() {
        let e = json!({ "claims": { "P569": [{ "mainsnak": { "datavalue": { "value": { "time": "+1828-09-09T00:00:00Z" } } } }],
                                    "P570": [{ "mainsnak": { "datavalue": { "value": { "time": "-0347-00-00T00:00:00Z" } } } }] } });
        assert_eq!(year(&e, "P569"), Some(1828));
        assert_eq!(year(&e, "P570"), Some(-347));
        assert_eq!(tidy("<a href=\"x\">Ana</a> &amp; Bo\n\n\nSecond"), "Ana & Bo\n\nSecond");
        assert_eq!(capital("novelista ruso"), "Novelista ruso");
    }

    #[test]
    fn answers_are_kept_and_can_be_refused() {
        let dir = std::env::temp_dir().join(format!("biblion-authors-{}", std::process::id()));
        let c = Client::new(&dir);
        assert!(c.kept("Ana", "es").is_none());
        let info = AuthorInfo { name: "Ana".into(), photo: true, ..Default::default() };
        c.keep("Ana", "es", Some(info.clone()), Some(b"img")).unwrap();
        assert_eq!(c.kept(" ana ", "es"), Some(Some(info)));
        assert_eq!(c.photo("Ana", "es").as_deref(), Some(&b"img"[..]));
        c.not_this("Ana", "es").unwrap();
        assert_eq!(c.kept("Ana", "es"), Some(None));
        assert!(c.photo("Ana", "es").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
