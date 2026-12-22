//! FictionBook: one XML file with the text, the metadata and the pictures,
//! often inside a zip (`.fb2.zip`, `.fbz`). The reader opens it as it is.

use std::io::Cursor;
use std::path::Path;

use base64::Engine;
use roxmltree::{Document, Node, ParsingOptions};

use super::util::{collapse_ws, read_limited, zip_names};
use super::Extracted;
use crate::{BookStats, Contributor, Error, Metadata, Result};

const MAX_BYTES: u64 = 256 * 1024 * 1024;

/// The book's XML, out of its zip when it has one.
pub fn read(path: &Path) -> Result<Vec<u8>> {
    let bytes = super::read_file(path, MAX_BYTES)?;
    if !bytes.starts_with(b"PK") {
        return Ok(bytes);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let name = zip_names(&zip).into_iter().find(|n| n.to_lowercase().ends_with(".fb2")).ok_or_else(|| Error::corrupt("fb2", "there is no book in this zip"))?;
    let entry = zip.by_name(&name)?;
    read_limited(entry, MAX_BYTES).map_err(|e| Error::corrupt("fb2", e))
}

/// Russian books often come in windows-1251: the first line says so.
fn decode(bytes: &[u8]) -> String {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_lowercase();
    let label = head.split_once("encoding=").and_then(|(_, r)| r.get(1..)?.split(['"', '\'']).next().map(str::to_owned));
    let encoding = label.and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes())).unwrap_or(encoding_rs::UTF_8);
    encoding.decode(bytes).0.into_owned()
}

fn parse(xml: &str) -> Result<Document<'_>> {
    Document::parse_with_options(xml.trim_start(), ParsingOptions { allow_dtd: true, nodes_limit: u32::MAX, ..Default::default() }).map_err(|e| Error::corrupt("fb2", e))
}

fn find<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.descendants().find(|c| c.tag_name().name() == name)
}

fn all_text(n: Node) -> String {
    collapse_ws(&n.descendants().filter(|t| t.is_text()).filter_map(|t| t.text()).collect::<Vec<_>>().join(" "))
}

fn text(n: Node, name: &str) -> Option<String> {
    find(n, name).map(all_text).filter(|t| !t.is_empty())
}

fn person(n: Node) -> Option<String> {
    let name = ["first-name", "middle-name", "last-name"].iter().filter_map(|p| text(n, p)).collect::<Vec<_>>().join(" ");
    if name.is_empty() { text(n, "nickname") } else { Some(name) }
}

pub fn extract(path: &Path) -> Result<Extracted> {
    let xml = decode(&read(path)?);
    let doc = parse(&xml)?;
    let root = doc.root_element();
    let mut m = Metadata { format_version: Some("FictionBook 2".into()), ..Default::default() };
    let mut cover = None;
    if let Some(info) = find(root, "title-info") {
        let people = |tag: &'static str| info.children().filter(move |n| n.tag_name().name() == tag).filter_map(person);
        m.title = text(info, "book-title");
        m.authors = people("author").collect();
        m.contributors = people("translator").map(|name| Contributor { name, role: "trl".into() }).collect();
        m.language = text(info, "lang");
        m.published = find(info, "date").and_then(|d| d.attribute("value").map(str::to_owned).or_else(|| text(info, "date")));
        m.tags = info.children().filter(|n| n.tag_name().name() == "genre").map(|g| all_text(g).replace('_', " ")).collect();
        m.description = find(info, "annotation").map(|a| a.children().filter(|c| c.is_element()).map(all_text).collect::<Vec<_>>().join("<br>"));
        if let Some(s) = info.children().find(|n| n.tag_name().name() == "sequence") {
            m.series = s.attribute("name").map(str::to_owned);
            m.series_index = s.attribute("number").and_then(|n| n.trim().parse().ok());
        }
        let image = find(info, "coverpage").and_then(|c| find(c, "image"));
        let id = image.and_then(|i| i.attributes().find(|a| a.name() == "href").map(|a| a.value().trim_start_matches('#')));
        let data = id.and_then(|id| root.children().find(|n| n.tag_name().name() == "binary" && n.attribute("id") == Some(id))).and_then(|b| b.text());
        cover = data.and_then(|t| {
            let clean: String = t.split_whitespace().collect();
            base64::engine::general_purpose::STANDARD.decode(clean).ok()
        });
    }
    if let Some(p) = find(root, "publish-info") {
        m.publisher = text(p, "publisher");
        m.isbn = text(p, "isbn");
    }
    Ok(Extracted { metadata: m, cover })
}

pub fn analyze(path: &Path) -> Result<BookStats> {
    let xml = decode(&read(path)?);
    let doc = parse(&xml)?;
    let (mut words, mut characters, mut chapters) = (0, 0, 0);
    for body in doc.root_element().children().filter(|n| n.tag_name().name() == "body") {
        for n in body.descendants() {
            if n.is_text() {
                let t = n.text().unwrap_or("");
                words += t.split_whitespace().count() as u64;
                characters += t.chars().filter(|c| !c.is_whitespace()).count() as u64;
            } else if body.attribute("name").is_none() && n.tag_name().name() == "section" && n.children().any(|c| c.tag_name().name() == "title") {
                chapters += 1;
            }
        }
    }
    let images = doc.root_element().children().filter(|n| n.tag_name().name() == "binary").count() as u32;
    Ok(BookStats::new(words, characters, chapters, images))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A tiny file whose entities would grow into gigabytes ("billion laughs").
    #[test]
    fn entities_that_never_end_are_refused() {
        let mut dtd = String::from("<!ENTITY a0 \"lol\">");
        for i in 1..10 {
            let p = i - 1;
            dtd.push_str(&format!("<!ENTITY a{i} \"{}\">", format!("&a{p};").repeat(10)));
        }
        let xml = format!("<?xml version=\"1.0\"?><!DOCTYPE FictionBook [{dtd}]><FictionBook><body><p>&a9;</p></body></FictionBook>");
        let started = std::time::Instant::now();
        assert!(parse(&xml).is_err());
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
    }

    #[test]
    fn a_russian_book_in_a_zip() {
        let cover = base64::engine::general_purpose::STANDARD.encode(b"\xff\xd8\xff cover");
        let xml = format!(
            r##"<?xml version="1.0" encoding="windows-1251"?>
<FictionBook xmlns="f" xmlns:l="l"><description><title-info><genre>sf_social</genre><author><first-name>Аркадий</first-name><last-name>Стругацкий</last-name></author><author><nickname>Борис</nickname></author><book-title>Пикник на обочине</book-title><annotation><p>Зона.</p></annotation><coverpage><image l:href="#c.jpg"/></coverpage><lang>ru</lang><sequence name="Мир" number="2"/></title-info><publish-info><publisher>АСТ</publisher></publish-info></description>
<body><section><title><p>Глава 1</p></title><p>Раз два три</p></section></body><body name="notes"><section><title><p>1</p></title><p>x</p></section></body><binary id="c.jpg">{cover}</binary></FictionBook>"##
        );
        let (bytes, ..) = encoding_rs::WINDOWS_1251.encode(&xml);
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.fb2.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.start_file("a.fb2", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
        zip.finish().unwrap();

        let e = extract(&path).unwrap();
        assert_eq!(e.metadata.title.as_deref(), Some("Пикник на обочине"));
        assert_eq!(e.metadata.authors, ["Аркадий Стругацкий", "Борис"]);
        assert_eq!((e.metadata.series.as_deref(), e.metadata.series_index), (Some("Мир"), Some(2.0)));
        assert_eq!((e.metadata.tags, e.cover), (vec!["sf social".to_owned()], Some(b"\xff\xd8\xff cover".to_vec())));
        let s = analyze(&path).unwrap();
        assert_eq!((s.chapters, s.images, s.words), (1, 1, 7));
    }
}
