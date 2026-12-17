//! Book catalogues that speak OPDS: a server of the user's own (Calibre-Web,
//! Komga, Kavita, Suwayomi…) or any other they add by hand. Biblion brings
//! none. Only the catalogue's own server is ever asked, with the login the
//! user gave it, and plain http only on their own network.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use roxmltree::{Document, Node};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::downloads::{fetch, Want};
use crate::free::{file_name, gathering, FreeError};
use crate::online::{Http, NetError, MAX_COVER_BYTES, MAX_JSON_BYTES};

pub const NAME: &str = "The catalog";
const ATOM: &str = "application/atom+xml, application/xml;q=0.9, */*;q=0.5";

/// A catalogue the user added.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

/// What the screen is told about one: never its password.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CatalogInfo {
    pub id: String,
    pub name: String,
    pub url: String,
    pub user: Option<String>,
}

impl From<&Catalog> for CatalogInfo {
    fn from(c: &Catalog) -> Self {
        Self { id: c.id.clone(), name: c.name.clone(), url: c.url.clone(), user: c.user.clone() }
    }
}

/// One page of a catalogue.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Feed {
    pub url: String,
    pub title: String,
    pub entries: Vec<Entry>,
    /// The next page.
    pub next: Option<String>,
    /// Where to search, with `{searchTerms}` for the words.
    pub search: Option<String>,
    #[serde(skip)]
    search_description: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Entry {
    pub title: String,
    pub authors: Vec<String>,
    pub summary: Option<String>,
    pub language: Option<String>,
    pub published: Option<String>,
    /// Another page of the catalogue: a shelf, an author, a series.
    pub link: Option<String>,
    pub cover: Option<String>,
    /// The files of a book, in the formats Biblion opens.
    pub files: Vec<File>,
    /// Formats offered that Biblion cannot open.
    pub others: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub url: String,
    /// "epub", "pdf", "cbz"…
    pub format: String,
    pub size: Option<u64>,
}

/// What a download is: kept in the list of downloads as its id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wanted {
    pub catalog: String,
    pub url: String,
    pub format: String,
    pub title: String,
    #[serde(default)]
    pub author: Option<String>,
}

/// The extension Biblion gives each kind of file.
fn format_of(kind: &str, href: &str) -> Option<&'static str> {
    let kind = kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let by_type = match kind.as_str() {
        "application/epub+zip" => Some("epub"),
        "application/pdf" => Some("pdf"),
        "application/x-cbz" | "application/vnd.comicbook+zip" => Some("cbz"),
        "application/x-cbr" | "application/vnd.comicbook-rar" => Some("cbr"),
        "application/x-cb7" | "application/x-cb7-compressed" => Some("cb7"),
        "application/x-cbt" => Some("cbt"),
        "application/x-mobipocket-ebook" => Some("mobi"),
        "application/vnd.amazon.ebook" | "application/x-mobi8-ebook" => Some("azw3"),
        "application/x-fictionbook+xml" | "application/fb2" => Some("fb2"),
        "image/vnd.djvu" | "image/x-djvu" => Some("djvu"),
        "text/plain" => Some("txt"),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Some("docx"),
        "application/vnd.oasis.opendocument.text" => Some("odt"),
        "application/rtf" | "text/rtf" => Some("rtf"),
        _ => None,
    };
    // Komga, Kavita and others say only "zip" or "rar": the name tells.
    by_type.or_else(|| {
        let path = href.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
        let ext = path.rsplit_once('.').map(|(_, e)| e)?;
        match (kind.as_str(), ext) {
            (_, "epub") => Some("epub"),
            (_, "pdf") => Some("pdf"),
            (_, "cbz") => Some("cbz"),
            (_, "cbr") => Some("cbr"),
            (_, "cb7") => Some("cb7"),
            ("application/zip" | "application/x-zip-compressed", _) => Some("cbz"),
            ("application/x-rar-compressed" | "application/vnd.rar", _) => Some("cbr"),
            _ => None,
        }
    })
    .or(match kind.as_str() {
        "application/zip" | "application/x-zip-compressed" => Some("cbz"),
        "application/x-rar-compressed" | "application/vnd.rar" => Some("cbr"),
        _ => None,
    })
}

/// Better first: the ones that read best in Biblion.
const ORDER: [&str; 15] = ["epub", "cbz", "pdf", "azw3", "mobi", "fb2", "cbr", "cb7", "cbt", "djvu", "docx", "odt", "rtf", "txt", ""];

/// Plain http only for a server at home: elsewhere the login and what is
/// read would travel in the open.
pub fn at_home(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_private() || ip.is_loopback() || ip.is_link_local() || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00 || (ip.segments()[0] & 0xffc0) == 0xfe80,
        Some(url::Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            d == "localhost" || [".local", ".lan", ".home", ".internal", ".localhost", ".home.arpa", ".ts.net"].iter().any(|end| d.ends_with(end)) || !d.contains('.') || d.parse::<IpAddr>().is_ok()
        }
        None => false,
    }
}

/// The address of a catalogue as the user typed it, made whole and checked.
pub fn address(text: &str) -> Result<Url, String> {
    let text = text.trim();
    let with_scheme = if text.contains("://") { text.to_owned() } else { format!("https://{text}") };
    let url = Url::parse(&with_scheme).map_err(|_| "This is not a web address".to_owned())?;
    match url.scheme() {
        "https" => {}
        "http" if at_home(&url) => {}
        "http" => return Err("Use https: plain http is only allowed for a server on your own network".into()),
        _ => return Err("This is not a web address".into()),
    }
    if url.host().is_none() || !url.username().is_empty() || url.password().is_some() {
        return Err("Put the user and password in their own fields".into());
    }
    Ok(url)
}

fn same_place(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme() && a.host() == b.host() && a.port_or_known_default() == b.port_or_known_default()
}

pub struct Catalogs {
    http: Http,
    covers: Http,
    /// Search templates found in OpenSearch descriptions.
    searches: Mutex<HashMap<String, Option<String>>>,
}

impl Default for Catalogs {
    fn default() -> Self {
        Self { http: Http::new(NAME, Duration::from_millis(150)), covers: Http::new(NAME, Duration::from_millis(30)), searches: Default::default() }
    }
}

impl Catalogs {
    /// A page of the catalogue, its first one when `url` is empty.
    pub fn feed(&self, c: &Catalog, url: &str) -> Result<Feed, NetError> {
        let url = self.inside(c, if url.is_empty() { &c.url } else { url })?;
        let bytes = self.http.ask_as(url.as_str(), &[], ATOM, MAX_JSON_BYTES, login(c).as_deref())?;
        let mut feed = parse_feed(&text(bytes)?, &url)?;
        if let Some(description) = feed.search_description.take() {
            feed.search = self.search_template(c, &description);
        }
        // Never a way out of the catalogue's server.
        let base = self.inside(c, &c.url)?;
        let keep = |u: &Option<String>| u.as_deref().and_then(|u| Url::parse(u).ok()).is_some_and(|u| same_place(&u, &base));
        if !keep(&feed.next) {
            feed.next = None;
        }
        if !keep(&feed.search.as_ref().map(|t| t.replace("{searchTerms}", "x"))) {
            feed.search = None;
        }
        for e in &mut feed.entries {
            if !keep(&e.link) {
                e.link = None;
            }
            if !keep(&e.cover) {
                e.cover = None;
            }
            e.files.retain(|f| keep(&Some(f.url.clone())));
        }
        Ok(feed)
    }

    fn search_template(&self, c: &Catalog, description: &str) -> Option<String> {
        if let Some(t) = self.searches.lock().unwrap().get(description) {
            return t.clone();
        }
        let url = self.inside(c, description).ok()?;
        let found = self
            .http
            .ask_as(url.as_str(), &[], "application/opensearchdescription+xml, application/xml;q=0.9", MAX_JSON_BYTES, login(c).as_deref())
            .ok()
            .and_then(|b| text(b).ok())
            .and_then(|xml| opensearch_template(&xml, &url));
        self.searches.lock().unwrap().insert(description.to_owned(), found.clone());
        found
    }

    pub fn cover(&self, c: &Catalog, url: &str) -> Result<Vec<u8>, NetError> {
        let url = self.inside(c, url)?;
        self.covers.ask_as(url.as_str(), &[], "image/*", MAX_COVER_BYTES, login(c).as_deref())
    }

    /// Checks that a page belongs to the catalogue's server.
    fn inside(&self, c: &Catalog, url: &str) -> Result<Url, NetError> {
        let base = address(&c.url).map_err(|e| NetError::Invalid(NAME, e))?;
        let url = Url::parse(url).map_err(|_| NetError::Invalid(NAME, "not a web address".into()))?;
        if !same_place(&url, &base) {
            return Err(NetError::Invalid(NAME, "a page on another server".into()));
        }
        Ok(url)
    }

    /// Downloads a book to `target`, gathered apart until it is whole.
    pub fn download(&self, c: &Catalog, w: &Wanted, target: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
        if target.exists() {
            return Ok(());
        }
        let url = self.inside(c, &w.url)?;
        let secure = url.scheme() == "https";
        let login = login(c);
        let tmp = gathering(target);
        std::fs::create_dir_all(&tmp)?;
        let file = tmp.join(format!("book.{}", w.format));
        let magic: &[u8] = match w.format.as_str() {
            "epub" | "cbz" | "docx" | "odt" => b"PK",
            "pdf" => b"%PDF",
            "cbr" => b"Rar!",
            "cb7" => b"7z",
            "djvu" => b"AT&T",
            _ => b"",
        };
        // These start with "<", as a web page would.
        let checked = matches!(w.format.as_str(), "fb2" | "txt" | "rtf");
        let open = |ask: &crate::downloads::Ask| self.http.open_as(ask, login.as_deref(), secure);
        fetch(&open, &Want { source: NAME, url: url.as_str(), magic, checked }, &file, cancel, progress)?;
        std::fs::rename(&file, target)?;
        let _ = std::fs::remove_dir_all(&tmp);
        Ok(())
    }
}

/// Where a book from a catalogue goes in the catalogues' folder: the
/// catalogue, its author, its title. One saved by Biblion 0.2 (with the
/// author in its name) stays where it is.
pub fn target(folder: &Path, c: &Catalog, w: &Wanted) -> PathBuf {
    let short = |s: &str, max| file_name(&s.chars().take(max).collect::<String>());
    let here = folder.join(short(&c.name, 60));
    let author = w.author.as_deref().filter(|a| !a.trim().is_empty());
    let by = author.map(|a| format!(" - {}", short(a, 50))).unwrap_or_default();
    let old = here.join(format!("{}{by}.{}", short(&w.title, 90), w.format));
    if old.exists() {
        return old;
    }
    let dir = match author {
        Some(a) => here.join(short(a, 60)),
        None => here,
    };
    dir.join(format!("{}.{}", short(&w.title, 90), w.format))
}

fn login(c: &Catalog) -> Option<String> {
    let user = c.user.as_deref().filter(|u| !u.is_empty())?;
    let both = format!("{user}:{}", c.password.as_deref().unwrap_or(""));
    Some(format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(both)))
}

fn text(bytes: Vec<u8>) -> Result<String, NetError> {
    String::from_utf8(bytes).map_err(|e| NetError::Invalid(NAME, e.to_string()))
}

fn named<'a, 'i: 'a>(n: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

fn words(n: Node) -> Option<String> {
    let t: String = n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<Vec<_>>().join(" ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

fn child_text(n: Node, name: &'static str) -> Option<String> {
    named(n, name).next().and_then(words)
}

/// Text that may come as escaped HTML: only its words.
fn plain(n: Node) -> Option<String> {
    let raw = words(n)?;
    if !raw.contains('<') {
        return Some(raw);
    }
    let mut out = String::new();
    let mut inside = false;
    for ch in raw.chars() {
        match ch {
            '<' => {
                inside = true;
                out.push(' ');
            }
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    let out = out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">");
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (!out.is_empty()).then_some(out)
}

pub fn parse_feed(xml: &str, at: &Url) -> Result<Feed, NetError> {
    let trimmed = xml.trim_start();
    if trimmed.starts_with('{') {
        return Err(NetError::Invalid(NAME, "it speaks OPDS 2, which Biblion cannot read yet".into()));
    }
    if trimmed.starts_with("<!DOCTYPE html") || trimmed.starts_with("<html") {
        return Err(NetError::Invalid(NAME, "this address is a web page, not an OPDS catalog".into()));
    }
    let doc = Document::parse_with_options(xml, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| NetError::Invalid(NAME, e.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "feed" {
        return Err(NetError::Invalid(NAME, "this is not an OPDS catalog".into()));
    }
    let resolve = |href: Option<&str>| href.and_then(|h| at.join(h.trim()).ok()).map(String::from);
    let mut feed = Feed { url: at.to_string(), title: child_text(root, "title").unwrap_or_default(), ..Default::default() };
    for l in named(root, "link") {
        let (rel, kind) = (l.attribute("rel").unwrap_or(""), l.attribute("type").unwrap_or(""));
        match rel {
            "next" => feed.next = resolve(l.attribute("href")),
            "search" if kind.contains("opensearchdescription") => feed.search_description = resolve(l.attribute("href")),
            "search" if kind.contains("atom") => {
                feed.search = l.attribute("href").map(|h| absolute_template(h, at));
            }
            _ => {}
        }
    }
    for e in named(root, "entry") {
        let mut entry = Entry {
            title: child_text(e, "title").unwrap_or_default(),
            authors: named(e, "author").filter_map(|a| child_text(a, "name")).take(6).collect(),
            summary: named(e, "summary").next().or_else(|| named(e, "content").next()).and_then(plain).map(|s| s.chars().take(1200).collect()),
            language: child_text(e, "language"),
            published: child_text(e, "issued").or_else(|| child_text(e, "published")),
            ..Default::default()
        };
        let mut thumb = None;
        for l in named(e, "link") {
            let (rel, kind, href) = (l.attribute("rel").unwrap_or(""), l.attribute("type").unwrap_or(""), l.attribute("href"));
            if rel == "http://opds-spec.org/acquisition" || rel == "http://opds-spec.org/acquisition/open-access" {
                match (format_of(kind, href.unwrap_or("")), resolve(href)) {
                    (Some(format), Some(url)) => {
                        if !entry.files.iter().any(|f| f.format == format) {
                            entry.files.push(File { url, format: format.into(), size: l.attribute("length").and_then(|n| n.parse().ok()) });
                        }
                    }
                    _ => entry.others += 1,
                }
            } else if rel.starts_with("http://opds-spec.org/acquisition") {
                // To buy, borrow or sample: not for here.
            } else if rel == "http://opds-spec.org/image/thumbnail" || rel == "x-stanza-cover-image-thumbnail" {
                thumb = resolve(href);
            } else if rel == "http://opds-spec.org/image" || rel == "x-stanza-cover-image" {
                entry.cover = entry.cover.or(resolve(href));
            } else if kind.contains("atom+xml") && !rel.contains("alternate") && entry.link.is_none() {
                entry.link = resolve(href);
            }
        }
        // The small picture is enough for a list.
        entry.cover = thumb.or(entry.cover);
        entry.files.sort_by_key(|f| ORDER.iter().position(|o| *o == f.format).unwrap_or(ORDER.len()));
        if entry.files.is_empty() && entry.link.is_none() && entry.others == 0 {
            continue;
        }
        feed.entries.push(entry);
    }
    Ok(feed)
}

/// Templates keep their braces: only the place is made whole.
fn absolute_template(href: &str, at: &Url) -> String {
    if href.contains("://") {
        return href.into();
    }
    let marker = "searchTermsMARK";
    let joined = at.join(&href.replace("{searchTerms}", marker)).map(String::from).unwrap_or_default();
    joined.replace(marker, "{searchTerms}")
}

fn opensearch_template(xml: &str, at: &Url) -> Option<String> {
    let doc = Document::parse(xml).ok()?;
    let urls: Vec<Node> = doc.descendants().filter(|n| n.tag_name().name() == "Url").collect();
    let best = urls.iter().find(|u| u.attribute("type").is_some_and(|t| t.contains("atom"))).or(urls.first())?;
    let t = best.attribute("template")?;
    t.contains("{searchTerms}").then(|| absolute_template(t, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xmlns:dc="http://purl.org/dc/terms/">
  <title>My library</title>
  <link rel="next" href="?page=2" type="application/atom+xml"/>
  <link rel="search" href="/opds/osd" type="application/opensearchdescription+xml"/>
  <entry>
    <title>Recently added</title>
    <id>new</id>
    <link rel="subsection" href="/opds/new" type="application/atom+xml;profile=opds-catalog;kind=acquisition"/>
  </entry>
  <entry>
    <title>Marianela</title>
    <author><name>Benito Pérez Galdós</name></author>
    <dc:language>es</dc:language>
    <summary type="html">&lt;p&gt;A &lt;b&gt;novel&lt;/b&gt; of 1878.&lt;/p&gt;</summary>
    <link rel="http://opds-spec.org/image/thumbnail" href="/cover/1/thumb"/>
    <link rel="http://opds-spec.org/image" href="/cover/1"/>
    <link rel="http://opds-spec.org/acquisition" href="/get/1.pdf" type="application/pdf" length="900"/>
    <link rel="http://opds-spec.org/acquisition" href="/get/1.epub" type="application/epub+zip"/>
    <link rel="http://opds-spec.org/acquisition" href="/get/1.lit" type="application/x-ms-reader"/>
    <link rel="http://opds-spec.org/acquisition/buy" href="https://shop.example/1" type="text/html"/>
  </entry>
  <entry>
    <title>Volume 1</title>
    <link rel="http://opds-spec.org/acquisition" href="/api/books/7/file/Vol%201.cbz" type="application/zip"/>
  </entry>
</feed>"#;

    #[test]
    fn reads_shelves_and_books() {
        let at = Url::parse("https://books.example/opds/").unwrap();
        let feed = parse_feed(FEED, &at).unwrap();
        assert_eq!(feed.title, "My library");
        assert_eq!(feed.next.as_deref(), Some("https://books.example/opds/?page=2"));
        assert_eq!(feed.search_description.as_deref(), Some("https://books.example/opds/osd"));
        assert_eq!(feed.entries.len(), 3);
        assert_eq!(feed.entries[0].link.as_deref(), Some("https://books.example/opds/new"));
        let book = &feed.entries[1];
        assert_eq!(book.authors, ["Benito Pérez Galdós"]);
        assert_eq!(book.summary.as_deref(), Some("A novel of 1878."));
        assert_eq!(book.cover.as_deref(), Some("https://books.example/cover/1/thumb"));
        assert_eq!(book.files.iter().map(|f| f.format.as_str()).collect::<Vec<_>>(), ["epub", "pdf"]);
        assert_eq!((book.files[1].size, book.others), (Some(900), 1));
        assert_eq!(feed.entries[2].files[0].format, "cbz");
    }

    #[test]
    fn finds_the_search() {
        let at = Url::parse("https://books.example/opds/osd").unwrap();
        let osd = r#"<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/"><Url type="text/html" template="/s?q={searchTerms}"/><Url type="application/atom+xml" template="/opds/search/{searchTerms}"/></OpenSearchDescription>"#;
        assert_eq!(opensearch_template(osd, &at).as_deref(), Some("https://books.example/opds/search/{searchTerms}"));
    }

    #[test]
    fn says_what_it_cannot_read() {
        let at = Url::parse("https://books.example/").unwrap();
        assert!(parse_feed("{\"metadata\":{}}", &at).unwrap_err().to_string().contains("OPDS 2"));
        assert!(parse_feed("<!DOCTYPE html><html></html>", &at).unwrap_err().to_string().contains("web page"));
    }

    #[test]
    fn plain_http_only_at_home() {
        assert!(address("192.168.1.20:8083/opds").is_ok_and(|u| u.scheme() == "https"));
        assert!(address("http://192.168.1.20:8083/opds").is_ok());
        assert!(address("http://nas.local/opds").is_ok());
        assert!(address("http://localhost:4567/api/opds/v1.2").is_ok());
        assert!(address("http://books.example.com/opds").is_err());
        assert!(address("https://ana:secret@books.example.com/opds").is_err());
        assert!(address("ftp://books.example.com").is_err());
    }

    #[test]
    fn stays_on_the_catalogs_server() {
        let c = Catalog { id: "1".into(), name: "Home".into(), url: "https://books.example/opds".into(), user: Some("ana".into()), password: Some("pw".into()) };
        let cs = Catalogs::default();
        assert!(cs.inside(&c, "https://books.example/get/1.epub").is_ok());
        assert!(cs.inside(&c, "https://evil.example/get/1.epub").is_err());
        assert!(cs.inside(&c, "http://books.example/get/1.epub").is_err());
        assert_eq!(login(&c).as_deref(), Some("Basic YW5hOnB3"));
        let w = Wanted { catalog: "1".into(), url: String::new(), format: "epub".into(), title: "A/B: tale".into(), author: Some("Ana".into()) };
        assert_eq!(target(Path::new("/books/Catalogs"), &c, &w), Path::new("/books/Catalogs/Home/Ana/A B tale.epub"));
        let nobody = Wanted { author: None, ..w };
        assert_eq!(target(Path::new("/books/Catalogs"), &c, &nobody), Path::new("/books/Catalogs/Home/A B tale.epub"));
    }

    /// Reads a real public catalog: `cargo test live_opds -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_opds() {
        let c = Catalog { id: "g".into(), name: "Gutenberg".into(), url: "https://www.gutenberg.org/ebooks.opds/".into(), user: None, password: None };
        let cs = Catalogs::default();
        let root = cs.feed(&c, "").unwrap();
        println!("{} — {} entries, search {:?}", root.title, root.entries.len(), root.search);
        let shelf = root.entries.iter().find_map(|e| e.link.clone()).unwrap();
        let page = cs.feed(&c, &shelf).unwrap();
        let book = page.entries.iter().find(|e| !e.files.is_empty() || e.link.is_some()).unwrap();
        println!("{} — {} entries; first: {:?}", page.title, page.entries.len(), book);
    }
}
