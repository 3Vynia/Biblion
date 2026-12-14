//! Wiktionary as dictionaries: each of its editions explains words of many
//! languages in its own, its own language included ("Spanish → Spanish").
//! The project github.com/xxyzz/wiktionary_stardict turns them into StarDict
//! files every few weeks, with the other forms of each word. The text is
//! Wiktionary's, CC BY-SA 4.0, and each file says so in its description.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

use crate::downloads::{fetch, Want};
use crate::free::FreeError;
use crate::freedict::Offer;
use crate::online::{Http, NetError};

pub const NAME: &str = "Wiktionary";
/// Every dictionary of the latest edition, on one page.
const LIST: &str = "https://xxyzz.github.io/wiktionary_stardict/";
const FILES: &str = "https://huggingface.co/buckets/xxyzz/wiktionary_stardict/resolve/";
/// The exact sizes, one small file per edition of Wiktionary.
const SIZES: &str = "https://github.com/xxyzz/wiktionary_stardict/releases/download/";
const MAX_LIST_BYTES: u64 = 4 * 1024 * 1024;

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
            let page = self.http.get(LIST, &[], MAX_LIST_BYTES)?;
            *offers = parse(&String::from_utf8_lossy(&page));
            if offers.is_empty() {
                return Err(NetError::Invalid(NAME, "an empty list".into()));
            }
        }
        Ok(offers.clone())
    }

    /// Downloads a dictionary into `dir` and checks that it is whole.
    /// Also says how the folders of its other editions start.
    pub fn download(&self, id: &str, dir: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(PathBuf, String), FreeError> {
        let offer = self.offers()?.into_iter().find(|o| o.id == id).ok_or(NetError::Http(NAME, 404))?;
        let file = offer.url.rsplit('/').next().unwrap_or_default().replace("%20", " ");
        let sizes = self.http.get_json(&format!("{SIZES}{}/{}.json", offer.edition, offer.to), &[])?;
        let size = exact_size(&sizes, &file).ok_or_else(|| NetError::Invalid(NAME, format!("no size for {file}")))?;
        let path = dir.join(format!("{}{}.tar.zst", offer.folder, offer.edition));
        let want = Want { source: NAME, url: &offer.url, magic: &[0x28, 0xB5, 0x2F, 0xFD], checked: false };
        fetch(&|ask| self.http.open(ask), &want, &path, cancel, progress)?;
        if std::fs::metadata(&path)?.len() != size {
            let _ = std::fs::remove_file(&path);
            return Err(NetError::Invalid(NAME, "the file is damaged".into()).into());
        }
        Ok((path, offer.folder))
    }
}

fn exact_size(list: &Value, file: &str) -> Option<u64> {
    list.as_array()?.iter().find(|d| d["filename"] == file)?["filesize"].as_u64()
}

/// Each one is `<a href="…/20261207/es/de-es.tar.zst?download=true">Alemán</a><span> 4156 entries, 299 KB</span>`.
fn parse(page: &str) -> Vec<Offer> {
    page.split("href=\"").skip(1).filter_map(offer).collect()
}

fn offer(link: &str) -> Option<Offer> {
    let (path, rest) = link.strip_prefix(FILES)?.split_once("?download=true\">")?;
    let mut parts = path.split('/');
    let (edition, to, file) = (parts.next()?, parts.next()?, parts.next()?);
    let from = file.strip_suffix(".tar.zst")?.strip_suffix(to)?.strip_suffix('-')?;
    // These make the names of the folder and of the file to ask for.
    let code = |c: &str| !c.is_empty() && c.len() < 40 && c.bytes().all(|b| b.is_ascii_lowercase() || b == b'-' || b == b' ');
    if parts.next().is_some() || !code(from) || !code(to) || edition.len() != 8 || !edition.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (name, rest) = rest.split_once("</a><span>")?;
    let (words, size) = rest.split_once("</span>")?.0.split_once(" entries,")?;
    let (size, unit) = size.trim().split_once(' ')?;
    let unit = match unit {
        "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        _ => 1.0,
    };
    Some(Offer {
        id: format!("wiktionary-{from}-{to}"),
        source: NAME,
        folder: format!("wiktionary-{from}-{to}-"),
        from: from.into(),
        to: to.into(),
        name: Some(name.trim().to_owned()).filter(|n| !n.is_empty() && !n.contains(['<', '&'])),
        words: words.trim().parse().ok()?,
        size: (size.parse::<f64>().ok()? * unit) as u64,
        edition: edition.into(),
        licence: Some("CC BY-SA"),
        url: format!("{FILES}{}", path.replace(' ', "%20")),
        sha512: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(path: &str, text: &str) -> String {
        format!("<li><a lang=\"es\" href=\"{FILES}{path}?download=true\">{text}</span></li>")
    }

    #[test]
    fn the_list_is_read_from_its_page() {
        let page = [
            "<a href=\"./fonts.html\">x</a>".to_owned(),
            link("20261207/es/es-es.tar.zst", "Español</a><span> 124929 entries, 23 MB"),
            link("20261207/en/roa-opt-en.tar.zst", "Old Galician-Portuguese</a><span> 5000 entries, 299 KB"),
            link("20261207/fr/gallo italique-fr.tar.zst", "Gallo</a><span> 10 entries, 1.5 MB"),
            link("../../x/es/../evil-es.tar.zst", "Evil</a><span> 1 entries, 1 KB"),
            link("20261207/es/de-fr.tar.zst", "Odd</a><span> 1 entries, 1 KB"),
            link("20261207/es/de-es.tar.zst", "No numbers</a><span>"),
        ]
        .concat();
        let offers = parse(&page);
        let seen: Vec<_> = offers.iter().map(|o| (o.from.as_str(), o.to.as_str(), o.words, o.size)).collect();
        assert_eq!(seen, [("es", "es", 124929, 23_000_000), ("roa-opt", "en", 5000, 299_000), ("gallo italique", "fr", 10, 1_500_000)]);
        assert_eq!((offers[0].id.as_str(), offers[0].folder.as_str(), offers[0].name.as_deref()), ("wiktionary-es-es", "wiktionary-es-es-", Some("Español")));
        assert!(offers[2].url.ends_with("/20261207/fr/gallo%20italique-fr.tar.zst"));
    }

    #[test]
    fn sizes_are_found_by_file() {
        let list = serde_json::json!([{ "filename": "de-es.tar.zst", "filesize": 5 }, { "filename": "es-es.tar.zst", "filesize": 7 }]);
        assert_eq!((exact_size(&list, "es-es.tar.zst"), exact_size(&list, "x"), exact_size(&Value::Null, "x")), (Some(7), None, None));
    }

    /// Asks the real sites: `cargo test live_wiktionary -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_wiktionary() {
        let (client, tmp) = (Client::default(), tempfile::tempdir().unwrap());
        let offers = client.offers().unwrap();
        println!("{} offers, {:?}", offers.len(), offers.iter().find(|o| o.id == "wiktionary-es-es"));
        let lib = biblion_core::Library::open(&tmp.path().join("data")).unwrap();
        let (path, _) = client.download("wiktionary-es-es", tmp.path(), &AtomicBool::new(false), &|_| {}).unwrap();
        println!("{:?}", lib.install_dictionary(&path).unwrap());
        assert_eq!(lib.define("dijeron")[0].word, "decir");
    }
}
