//! FreeDict: free dictionaries between languages, downloaded one by one when
//! the user asks. It publishes its list for programs like this one. Biblion
//! ships none of them; each keeps its own licence, shown next to it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha512};

use crate::downloads::{fetch, Want};
use crate::free::FreeError;
use crate::online::{text, Http, NetError};

pub const NAME: &str = "FreeDict";
const LIST: &str = "https://freedict.org/freedict-database.json";
const FILES: &str = "https://download.freedict.org/";

/// The list does not say the licences, so these were read in each file
/// (December 2026). All the others come from WikDict (see `licence`).
const GPL: &str = "\
    afr-deu afr-eng ara-eng bre-fra ces-eng ckb-kmr cym-eng dan-eng deu-eng deu-ita deu-kur deu-nld deu-por deu- \
    tur eng-afr eng-ara eng-ces eng-cym eng-dan eng-deu eng-ell eng-fra eng-gle eng-hin eng-hun eng-lat eng-lit \
    eng-nld eng-pol eng-por eng-rom eng-srp eng-swh eng-tur fra-bre fra-eng fra-nld gla-deu gle-eng gle-pol hrv- \
    eng hun-eng isl-eng ita-deu kha-deu kha-eng kur-deu kur-eng kur-tur lat-deu lat-eng lit-eng mkd-bul nld-deu \
    nld-eng nld-fra nno-nob oci-cat pol-gle por-deu por-eng san-deu slk-eng slv-eng spa-ast spa-deu spa-eng spa- \
    por srp-eng swe-eng swh-eng tur-deu tur-eng wol-fra";

/// Its own notes say the original has no clear licence.
const LEFT_OUT: [&str; 1] = ["eng-hrv"];

/// A dictionary that can be downloaded.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Offer {
    /// Its own among every source: "eng-spa", "wiktionary-es-es".
    pub id: String,
    pub source: &'static str,
    /// How the folders it is installed in start, whatever the edition.
    pub folder: String,
    pub from: String,
    pub to: String,
    /// What its source calls the first language, for those without a code.
    pub name: Option<String>,
    pub words: u64,
    /// Bytes to download.
    pub size: u64,
    pub edition: String,
    /// Unknown for dictionaries newer than this version of Biblion; what is
    /// installed always shows its own terms.
    pub licence: Option<&'static str>,
    #[serde(skip)]
    pub url: String,
    #[serde(skip)]
    pub sha512: String,
}

pub struct Client {
    http: Http,
    offers: Mutex<Vec<Offer>>,
}

impl Default for Client {
    fn default() -> Self {
        Self { http: Http::new(NAME, Duration::from_millis(500)), offers: Mutex::default() }
    }
}

impl Client {
    /// The list, asked once per session.
    pub fn offers(&self) -> Result<Vec<Offer>, NetError> {
        let mut offers = self.offers.lock().unwrap();
        if offers.is_empty() {
            *offers = parse(&self.http.get_json(LIST, &[])?);
            if offers.is_empty() {
                return Err(NetError::Invalid(NAME, "an empty list".into()));
            }
        }
        Ok(offers.clone())
    }

    /// Downloads a dictionary into `dir` and checks it is the published one.
    /// Also says how the folders of its other editions start.
    pub fn download(&self, id: &str, dir: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(PathBuf, String), FreeError> {
        let offer = self.offers()?.into_iter().find(|o| o.id == id).ok_or(NetError::Http(NAME, 404))?;
        let path = dir.join(file_name(&offer));
        let want = Want { source: NAME, url: &offer.url, magic: b"\xFD7zXZ", checked: false };
        fetch(&|ask| self.http.open(ask), &want, &path, cancel, progress)?;
        check(&path, &offer.sha512).inspect_err(|_| drop(fs::remove_file(&path)))?;
        Ok((path, offer.folder))
    }
}

/// The name decides the folder it is installed in, so it is always the same:
/// "freedict-eng-spa-2026.12.07.tar.xz".
fn file_name(o: &Offer) -> String {
    format!("{}{}.tar.xz", o.folder, o.edition)
}

/// How the folders of one dictionary start, whatever the edition.
fn folder_prefix(id: &str) -> String {
    format!("freedict-{id}-")
}

fn check(path: &Path, sha512: &str) -> Result<(), FreeError> {
    let sum: String = Sha512::digest(fs::read(path)?).iter().map(|b| format!("{b:02x}")).collect();
    if sum.eq_ignore_ascii_case(sha512) { Ok(()) } else { Err(NetError::Invalid(NAME, "the file is damaged".into()).into()) }
}

fn licence(id: &str, edition: &str) -> Option<&'static str> {
    // WikDict makes its dictionaries from Wiktionary and dates the editions.
    let dated = edition.split('.').next().is_some_and(|y| y.len() == 4 && y.starts_with("20"));
    match id {
        _ if GPL.split(' ').any(|g| g == id) => Some("GNU GPL"),
        "jpn-eng" | "jpn-deu" | "jpn-fra" | "jpn-rus" => Some("CC BY-SA"),
        "swh-pol" => Some("GNU FDL"),
        _ if dated => Some("CC BY-SA"),
        _ => None,
    }
}

fn parse(list: &Value) -> Vec<Offer> {
    let code = |c: &str| c.len() == 3 && c.bytes().all(|b| b.is_ascii_lowercase());
    let number = |v: &Value| text(v).and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
    let all = list.as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter()
        .filter_map(|d| {
            let id = text(&d["name"])?;
            let (from, to) = id.split_once('-').filter(|(a, b)| code(a) && code(b))?;
            let release = d["releases"].as_array()?.iter().find(|r| r["platform"] == "stardict")?;
            let url = text(&release["URL"]).filter(|u| u.starts_with(FILES) && u.ends_with(".tar.xz"))?;
            let edition = text(&release["version"]).filter(|e| e.bytes().all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b)))?;
            let sha512 = text(&release["checksum"]).filter(|s| s.len() == 128)?;
            (!LEFT_OUT.contains(&id.as_str())).then(|| Offer {
                source: NAME,
                folder: folder_prefix(&id),
                name: None,
                from: from.into(),
                to: to.into(),
                words: number(&d["headwords"]),
                size: number(&release["size"]),
                licence: licence(&id, &edition),
                id: id.clone(),
                edition,
                url,
                sha512,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, version: &str, url: &str) -> Value {
        serde_json::json!({ "name": name, "headwords": "68800", "releases": [
            { "platform": "slob", "URL": "https://download.freedict.org/x.slob", "version": version },
            { "platform": "stardict", "URL": url, "version": version, "size": "3163560", "checksum": "a".repeat(128) },
        ]})
    }

    #[test]
    fn only_sound_entries_are_offered() {
        let good = "https://download.freedict.org/dictionaries/x/x.stardict.tar.xz";
        let list = serde_json::json!([
            entry("eng-spa", "2026.12.07", good),
            entry("spa-eng", "0.3.1", good),
            entry("eng-hrv", "0.1.2", good),
            entry("new-one", "0.1", good),
            entry("deu-fra", "2026.12.07", "https://example.com/x.stardict.tar.xz"),
            entry("fra-deu", "../../x", good),
            entry("../evil", "1", good),
            { "software": {} },
        ]);
        let offers = parse(&list);
        let seen: Vec<_> = offers.iter().map(|o| (o.id.as_str(), o.licence)).collect();
        assert_eq!(seen, [("eng-spa", Some("CC BY-SA")), ("spa-eng", Some("GNU GPL")), ("new-one", None)]);
        assert_eq!((offers[0].words, offers[0].size), (68800, 3163560));
        assert_eq!(file_name(&offers[0]), "freedict-eng-spa-2026.12.07.tar.xz");
        assert!(parse(&Value::Null).is_empty());
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("x");
        fs::write(&path, "abc").unwrap();
        let abc = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";
        assert!(check(&path, abc).is_ok());
        assert!(check(&path, &"0".repeat(128)).is_err());
    }

    /// Asks the real site: `cargo test live_freedict -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_freedict() {
        let (client, tmp) = (Client::default(), tempfile::tempdir().unwrap());
        let offers = client.offers().unwrap();
        println!("{} offers, {} without a known licence", offers.len(), offers.iter().filter(|o| o.licence.is_none()).count());
        let lib = biblion_core::Library::open(&tmp.path().join("data")).unwrap();
        for (id, word) in [("eng-spa", "lighthouses"), ("spa-deu", "casa"), ("deu-eng", "Haus")] {
            let (path, _) = client.download(id, tmp.path(), &AtomicBool::new(false), &|_| {}).unwrap();
            let start = std::time::Instant::now();
            lib.install_dictionary(&path).unwrap();
            println!("{id} installed in {:?}", start.elapsed());
            let found = lib.define(word);
            println!("{:?}", found.last().map(|d| (&d.dictionary, &d.word, d.body.chars().take(160).collect::<String>())));
            assert!(!found.is_empty());
        }
        for d in lib.list_dictionaries() {
            println!("{} | {:?}", d.id, d.about.map(|a| a.chars().take(90).collect::<String>()));
        }
    }
}
