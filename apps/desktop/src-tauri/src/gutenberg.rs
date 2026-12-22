//! Project Gutenberg, through its OPDS catalogue: the site's pages are for
//! people only, OPDS is what it offers to reading apps. Its terms want no more
//! requests than a person with a browser would make: one page per search, the
//! next only when asked, and the covers of the books on screen, once each.

use std::time::Duration;

use roxmltree::{Document, Node};

use crate::free::{is_language, FreeBook, FreeDetails, FreePage, Part, Search, Sort, Topic};
use crate::online::{Http, NetError, MAX_COVER_BYTES, MAX_JSON_BYTES};

const SITE: &str = "https://www.gutenberg.org";
pub const NAME: &str = "Project Gutenberg";
/// Its terms for OPDS apps ask for a page where the developer can be reached.
const USER_AGENT: &str = concat!("Biblion/", env!("CARGO_PKG_VERSION"), " (+https://github.com/3Vynia/Biblion)");
const PAGE: u32 = 25;

pub struct Client {
    pub http: Http,
    /// Apart, so that covers never make a search or a download wait.
    covers: Http,
}

impl Client {
    pub fn new() -> Self {
        // The pause its own instructions ask for is 2 s between downloads;
        // these are single requests made by a person.
        Self {
            http: Http::named(USER_AGENT, NAME, Duration::from_secs(1)),
            covers: Http::named(USER_AGENT, NAME, Duration::from_millis(200)),
        }
    }

    pub fn search(&self, words: &[String], search: &Search) -> Result<FreePage, NetError> {
        let query = query(words, search);
        let start = (search.page * PAGE + 1).to_string();
        let sort = match search.sort {
            Sort::Popular => "downloads",
            Sort::Newest => "release_date",
            Sort::Title => "title",
        };
        let mut params = vec![("sort_order", sort), ("start_index", start.as_str())];
        if !query.is_empty() {
            params.push(("query", &query));
        }
        parse_search(&self.feed(&format!("{SITE}/ebooks/search.opds/"), &params)?)
    }

    pub fn details(&self, id: &str) -> Result<FreeDetails, NetError> {
        check(id)?;
        parse_details(&self.feed(&format!("{SITE}/ebooks/{id}.opds"), &[])?, id)
    }

    pub fn cover(&self, id: &str) -> Result<Vec<u8>, NetError> {
        check(id)?;
        self.covers.get(&format!("{SITE}/cache/epub/{id}/pg{id}.cover.medium.jpg"), &[], MAX_COVER_BYTES)
    }

    fn feed(&self, url: &str, query: &[(&str, &str)]) -> Result<String, NetError> {
        let bytes = self.http.get(url, query, MAX_JSON_BYTES)?;
        String::from_utf8(bytes).map_err(|e| NetError::Invalid(NAME, e.to_string()))
    }
}

/// Plain words, then "s." before words of a subject and "l." before a language.
fn query(words: &[String], search: &Search) -> String {
    let mut q = words.to_vec();
    q.extend(search.topic.map(|t| match t {
        Topic::Adventure => "s.adventure",
        Topic::Mystery => "s.detective",
        Topic::Horror => "s.horror",
        Topic::Scifi => "s.science s.fiction",
        Topic::Fantasy => "s.fantasy",
        Topic::Romance => "s.love",
        Topic::Humor => "s.humor",
        Topic::Stories => "s.short s.stories",
        Topic::Children => "s.juvenile",
        Topic::Poetry => "s.poetry",
        Topic::Drama => "s.drama",
        Topic::History => "s.history",
        Topic::Philosophy => "s.philosophy",
    }.to_owned()));
    if crate::free::language(&search.language).is_some() {
        q.push(format!("l.{}", search.language));
    }
    q.join(" ")
}

fn check(id: &str) -> Result<(), NetError> {
    let ok = !id.is_empty() && id.len() < 9 && id.bytes().all(|b| b.is_ascii_digit());
    if ok { Ok(()) } else { Err(NetError::Invalid(NAME, format!("not a book number: {id}"))) }
}

fn parse(xml: &str) -> Result<Document<'_>, NetError> {
    Document::parse(xml).map_err(|e| NetError::Invalid(NAME, e.to_string()))
}

fn named<'a, 'i: 'a>(n: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| c.tag_name().name() == name)
}

fn text(n: Node, name: &'static str) -> Option<String> {
    let t = named(n, name).next()?.text()?.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

fn is_count(t: &str) -> bool {
    t.strip_suffix(" downloads").or(t.strip_suffix(" download")).is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit() || b == b','))
}

fn parse_search(xml: &str) -> Result<FreePage, NetError> {
    let doc = parse(xml)?;
    let root = doc.root_element();
    let items = named(root, "entry")
        .filter_map(|e| {
            // Links to authors, subjects and sort orders come as entries too.
            let id = text(e, "id")?;
            let id = id.rsplit('/').next()?.strip_suffix(".opds")?;
            check(id).ok()?;
            // Books without an author say how often they are downloaded there.
            let authors = text(e, "content").filter(|t| !is_count(t)).into_iter().collect();
            let title = text(e, "title")?;
            // Books in other languages say so at the end: "Marianela (Spanish)".
            let title = title.strip_suffix(')').and_then(|t| t.rsplit_once(" (")).filter(|(_, l)| is_language(l)).map_or(title.as_str(), |(t, _)| t);
            Some(FreeBook { id: id.into(), title: title.into(), authors, language: None, duration: None })
        })
        .collect();
    let more = named(root, "link").any(|l| l.attribute("rel") == Some("next"));
    Ok(FreePage { items, more })
}

fn parse_details(xml: &str, id: &str) -> Result<FreeDetails, NetError> {
    let doc = parse(xml)?;
    // One entry per edition (with and without images) of the same book.
    let entries: Vec<Node> = named(doc.root_element(), "entry").collect();
    let first = *entries.first().ok_or(NetError::Http(NAME, 404))?;

    let links = entries.iter().flat_map(|e| named(*e, "link")).filter(|l| l.attribute("type") == Some("application/epub+zip"));
    let rank = |href: &str| ["epub3.images", "epub.images", "epub.noimages"].iter().position(|k| href == format!("{SITE}/ebooks/{id}.{k}"));
    let files: Vec<Part> = links
        .filter_map(|l| {
            let href = l.attribute("href")?;
            let size = l.attribute("length").and_then(|n| n.parse().ok()).unwrap_or(0);
            Some((rank(href)?, Part { url: href.into(), name: String::new(), size }))
        })
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, part)| part)
        .into_iter()
        .collect();

    let paragraphs = first.descendants().filter(|n| n.tag_name().name() == "p");
    let description = paragraphs
        .filter_map(|p| {
            let t: String = p.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
            t.trim().strip_prefix("Summary:").map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        })
        .next();
    let subjects = named(first, "category")
        .filter(|c| c.attribute("scheme").is_some_and(|s| s.ends_with("LCSH")))
        .filter_map(|c| c.attribute("term").map(str::to_owned))
        .take(8)
        .collect();

    Ok(FreeDetails {
        id: id.into(),
        title: text(first, "title").ok_or(NetError::Invalid(NAME, "a book without a title".into()))?,
        authors: named(first, "author").filter_map(|a| text(a, "name")).map(|n| natural(&n)).collect(),
        description,
        languages: named(first, "language").filter_map(|l| l.text().map(str::to_owned)).collect(),
        subjects,
        rights: text(first, "rights"),
        url: format!("{SITE}/ebooks/{id}"),
        size: files.iter().map(|f| f.size).sum(),
        parts: files.len(),
        files,
        ..Default::default()
    })
}

/// "Shelley, Mary" → "Mary Shelley".
fn natural(name: &str) -> String {
    match name.split_once(", ") {
        Some((last, first)) if !first.contains(',') => format!("{first} {last}"),
        _ => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = r#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:dcterms="http://purl.org/dc/terms/">"#;

    #[test]
    fn filters_go_in_the_query() {
        let s = Search { language: "es".into(), topic: Some(Topic::Scifi), ..Default::default() };
        assert_eq!(query(&["verne".into()], &s), "verne s.science s.fiction l.es");
        assert_eq!(query(&[], &Search { language: "xx".into(), ..Default::default() }), "");
    }

    #[test]
    fn only_books_are_results() {
        let page = parse_search(&format!(
            r#"{HEAD}<link rel="next" href="/ebooks/search.opds/?start_index=26"/>
            <entry><id>https://www.gutenberg.org/ebooks/authors/search.opds/?query=x</id><title>Authors</title></entry>
            <entry><id>https://www.gutenberg.org/ebooks/84.opds</id><title>Frankenstein;
              or, The modern Prometheus (Spanish)</title><content type="text">Mary Wollstonecraft Shelley</content></entry>
            <entry><id>https://www.gutenberg.org/ebooks/16119.opds</id><title>Doctrina Christiana</title><content type="text">597 downloads</content></entry></feed>"#
        ))
        .unwrap();
        assert!(page.more);
        assert_eq!(page.items.len(), 2);
        assert!(page.items[1].authors.is_empty());
        assert_eq!((page.items[0].id.as_str(), page.items[0].title.as_str()), ("84", "Frankenstein; or, The modern Prometheus"));
        assert!(parse_search("<html><br></html>").is_err());
    }

    #[test]
    fn details_pick_the_best_epub() {
        let entry = |links: &str| format!(
            r#"<entry><title>Frankenstein</title><content type="xhtml"><div><p>Note: x</p><p>
            Summary:
            "Frankenstein" is a <i>novel</i>.</p></div></content><rights>Public domain in the USA.</rights>
            <author><name>Shelley, Mary Wollstonecraft</name></author>
            <category scheme="http://purl.org/dc/terms/LCSH" term="Horror tales"/><category scheme="http://purl.org/dc/terms/LCC" term="PR"/>
            <dcterms:language>en</dcterms:language>{links}</entry>"#
        );
        let link = |kind: &str, host: &str, n: u32| format!(r#"<link type="application/epub+zip" length="{n}" href="https://{host}/ebooks/84.{kind}"/>"#);
        let www = "www.gutenberg.org";
        let xml = format!("{HEAD}{}{}</feed>", entry(&link("epub.noimages", www, 1)), entry(&(link("epub.images", www, 2) + &link("epub3.images", www, 3))));
        let d = parse_details(&xml, "84").unwrap();
        assert_eq!((d.size, d.parts, d.files[0].url.as_str()), (3, 1, "https://www.gutenberg.org/ebooks/84.epub3.images"));
        assert_eq!((d.authors, d.languages, d.subjects), (vec!["Mary Wollstonecraft Shelley".to_owned()], vec!["en".to_owned()], vec!["Horror tales".to_owned()]));
        assert_eq!(d.description.unwrap(), "\"Frankenstein\" is a novel.");

        // Nothing to read, or a link to somewhere else: nothing to download.
        let xml = format!("{HEAD}{}</feed>", entry(&link("epub3.images", "example.com", 3)));
        assert_eq!(parse_details(&xml, "84").unwrap().parts, 0);
        assert!(check("84/../1").is_err() && check("").is_err());
    }
}
