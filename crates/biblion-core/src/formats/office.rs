//! Word (DOCX) and OpenDocument (ODT) texts: both are zips of XML. What
//! matters for reading is kept (headings, emphasis, lists, tables, pictures,
//! links and notes); page layout is not.

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use roxmltree::{Document as Xml, Node, ParsingOptions};
use zip::ZipArchive;

use super::document::{escape, Document};
use super::util::{read_limited, resolve_zip_path};
use super::{MAX_COVER_BYTES, MAX_META_BYTES};
use crate::{Error, Metadata, Result};

const MAX_TEXT_BYTES: u64 = 256 * 1024 * 1024;
/// Tables inside tables inside… only come from broken files.
const MAX_DEPTH: usize = 40;

struct Package {
    zip: ZipArchive<BufReader<File>>,
    kind: &'static str,
}

impl Package {
    fn open(path: &Path, kind: &'static str) -> Result<Self> {
        let f = File::open(path).map_err(|e| Error::io(path, e))?;
        let zip = ZipArchive::new(BufReader::new(f)).map_err(|e| Error::corrupt(kind, format!("{e} (it may have a password)")))?;
        Ok(Self { zip, kind })
    }

    fn bytes(&mut self, name: &str, limit: u64) -> Option<Vec<u8>> {
        read_limited(self.zip.by_name(name).ok()?, limit).ok()
    }

    fn text(&mut self, name: &str, limit: u64) -> Option<String> {
        self.bytes(name, limit).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_owned())
    }

    fn required(&mut self, name: &str) -> Result<String> {
        let kind = self.kind;
        self.text(name, MAX_TEXT_BYTES).ok_or_else(|| Error::corrupt(kind, format!("{name} is missing")))
    }

    fn parse<'a>(&self, xml: &'a str) -> Result<Xml<'a>> {
        // Texts this size have far more nodes than the parser's default cap.
        let options = ParsingOptions { allow_dtd: false, nodes_limit: u32::MAX, ..Default::default() };
        Xml::parse_with_options(xml, options).map_err(|e| Error::corrupt(self.kind, e))
    }
}

/// An attribute by its local name: prefixes vary between programs.
fn attr<'a>(n: &Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}

fn child<'a, 'i>(n: &Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.tag_name().name() == name)
}

/// For a cell as wide as several columns.
fn columns(span: Option<&str>) -> String {
    match span.and_then(|s| s.parse::<u32>().ok()) {
        Some(n @ 2..=200) => format!(" colspan=\"{n}\""),
        _ => String::new(),
    }
}

fn web_link(href: &str) -> bool {
    href.starts_with("http://") || href.starts_with("https://") || href.starts_with("mailto:")
}

/// Text of a paragraph being built, as XHTML and as plain text.
#[derive(Default)]
struct Run {
    html: String,
    plain: String,
}

impl Run {
    fn push(&mut self, s: &str, tags: &[&str]) {
        if s.is_empty() {
            return;
        }
        for t in tags {
            self.html += &format!("<{t}>");
        }
        self.html += &escape(s);
        for t in tags.iter().rev() {
            self.html += &format!("</{t}>");
        }
        self.plain += s;
    }

    fn line_break(&mut self) {
        self.html += "<br/>";
        self.plain.push(' ');
    }

    /// Adjacent runs with the same look are one: "<b>a</b><b>b</b>".
    fn html(&self) -> String {
        let mut s = self.html.clone();
        for t in ["i", "b", "sup", "sub"] {
            s = s.replace(&format!("</{t}><{t}>"), "");
        }
        s
    }

    fn is_empty(&self) -> bool {
        self.plain.trim().is_empty() && !self.html.contains("<img")
    }
}

/// `docProps/core.xml` and `meta.xml` share the Dublin Core names.
fn properties(xml: &str, author: &[&str], keywords: &str) -> Metadata {
    let mut m = Metadata::default();
    let Ok(doc) = Xml::parse(xml) else { return m };
    let get = |name: &str| doc.descendants().find(|n| n.tag_name().name() == name).and_then(|n| n.text()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned);
    // "Document1", "Microsoft Word - x.doc": made up by the program.
    m.title = get("title").filter(|t| !t.starts_with("Microsoft Word") && !t.to_lowercase().ends_with(".doc") && !t.to_lowercase().ends_with(".docx"));
    m.authors = author.iter().find_map(|a| get(a)).into_iter().collect();
    m.description = get("description");
    m.language = get("language");
    m.tags = get(keywords).map(|k| k.split([',', ';']).map(|t| t.trim().to_owned()).collect()).unwrap_or_default();
    m
}

// ── DOCX ─────────────────────────────────────────────────────────────────

/// The metadata alone, without reading the text.
pub fn docx_metadata(path: &Path) -> Result<Metadata> {
    let mut p = Package::open(path, "docx")?;
    if p.zip.by_name("word/document.xml").is_err() {
        return Err(Error::corrupt("docx", "not a Word document"));
    }
    Ok(p.text("docProps/core.xml", MAX_META_BYTES).map(|x| properties(&x, &["creator"], "keywords")).unwrap_or_default())
}

struct Docx<'p> {
    package: &'p mut Package,
    doc: Document,
    /// Style id → heading level.
    headings: HashMap<String, u8>,
    links: HashMap<String, String>,
    notes: HashMap<String, Run>,
    /// (list, level) → numbered?
    numbered: HashMap<(String, String), bool>,
    /// Lists open now.
    lists: Vec<&'static str>,
}

pub fn read_docx(path: &Path) -> Result<Document> {
    let metadata = docx_metadata(path)?;
    let mut package = Package::open(path, "docx")?;
    let body = package.required("word/document.xml")?;
    let styles = package.text("word/styles.xml", MAX_META_BYTES).unwrap_or_default();
    let numbering = package.text("word/numbering.xml", MAX_META_BYTES).unwrap_or_default();
    let rels = package.text("word/_rels/document.xml.rels", MAX_META_BYTES).unwrap_or_default();
    let notes = [("footnote", "word/footnotes.xml"), ("endnote", "word/endnotes.xml")].map(|(kind, f)| (kind, package.text(f, MAX_TEXT_BYTES).unwrap_or_default()));
    let xml = package.parse(&body)?;

    let mut d = Docx {
        headings: Xml::parse(&styles).map(|x| docx_headings(&x)).unwrap_or_default(),
        numbered: Xml::parse(&numbering).map(|x| docx_numbering(&x)).unwrap_or_default(),
        links: Xml::parse(&rels)
            .map(|x| x.descendants().filter_map(|n| Some((attr(&n, "Id")?.to_owned(), attr(&n, "Target")?.to_owned()))).collect())
            .unwrap_or_default(),
        notes: HashMap::new(),
        package: &mut package,
        doc: Document::new(metadata),
        lists: Vec::new(),
    };
    for (kind, xml) in &notes {
        let Ok(x) = Xml::parse(xml) else { continue };
        for n in x.root_element().children().filter(|n| n.tag_name().name() == *kind) {
            let mut run = Run::default();
            for p in n.descendants().filter(|n| n.tag_name().name() == "p") {
                if !run.is_empty() {
                    run.line_break();
                }
                d.runs(p, &mut run, 0);
            }
            if let (Some(id), false) = (attr(&n, "id"), run.is_empty()) {
                d.notes.insert(format!("{kind}{id}"), run);
            }
        }
    }
    if let Some(body) = xml.descendants().find(|n| n.tag_name().name() == "body") {
        d.blocks(body, 0);
        d.close_lists(0);
    }
    Ok(d.doc)
}

fn docx_headings(x: &Xml) -> HashMap<String, u8> {
    let mut out = HashMap::new();
    for s in x.descendants().filter(|n| n.tag_name().name() == "style") {
        let Some(id) = attr(&s, "styleId") else { continue };
        let name = child(&s, "name").and_then(|n| attr(&n, "val")).unwrap_or("").to_lowercase();
        let by_name = name.strip_prefix("heading ").and_then(|n| n.parse().ok()).or((name == "title").then_some(1));
        let outline = child(&s, "pPr").and_then(|p| child(&p, "outlineLvl")).and_then(|o| attr(&o, "val")?.parse::<u8>().ok()).filter(|n| *n < 6).map(|n| n + 1);
        if let Some(level) = by_name.or(outline) {
            out.insert(id.to_owned(), level);
        }
    }
    out
}

fn docx_numbering(x: &Xml) -> HashMap<(String, String), bool> {
    let mut kinds: HashMap<&str, Vec<(&str, bool)>> = HashMap::new();
    for a in x.descendants().filter(|n| n.tag_name().name() == "abstractNum") {
        let levels = a.children().filter(|n| n.tag_name().name() == "lvl").filter_map(|l| {
            let format = child(&l, "numFmt").and_then(|f| attr(&f, "val")).unwrap_or("decimal");
            Some((attr(&l, "ilvl")?, !matches!(format, "bullet" | "none")))
        });
        kinds.insert(attr(&a, "abstractNumId").unwrap_or(""), levels.collect());
    }
    let mut out = HashMap::new();
    for n in x.descendants().filter(|n| n.tag_name().name() == "num") {
        let levels = child(&n, "abstractNumId").and_then(|a| kinds.get(attr(&a, "val")?));
        for (level, numbered) in levels.into_iter().flatten() {
            out.insert((attr(&n, "numId").unwrap_or("").to_owned(), (*level).to_owned()), *numbered);
        }
    }
    out
}

impl Docx<'_> {
    fn blocks(&mut self, parent: Node, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        for n in parent.children() {
            match n.tag_name().name() {
                "p" => self.paragraph(n),
                "tbl" => {
                    self.close_lists(0);
                    self.doc.block("<table>", "");
                    for row in n.children().filter(|n| n.tag_name().name() == "tr") {
                        self.doc.block("<tr>", "");
                        for cell in row.children().filter(|n| n.tag_name().name() == "tc") {
                            let mut run = Run::default();
                            self.cell(cell, &mut run, depth + 1);
                            let span = child(&cell, "tcPr").and_then(|p| child(&p, "gridSpan")).and_then(|s| attr(&s, "val"));
                            self.doc.block(&format!("<td{}>{}</td>", columns(span), run.html()), &run.plain);
                        }
                        self.doc.block("</tr>", "");
                    }
                    self.doc.block("</table>\n", "");
                }
                "sdt" | "sdtContent" | "ins" | "customXml" | "smartTag" => self.blocks(n, depth + 1),
                _ => {}
            }
        }
    }

    /// A cell's paragraphs, on one line each. Tables inside it are flattened.
    fn cell(&mut self, cell: Node, run: &mut Run, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        for n in cell.children() {
            match n.tag_name().name() {
                "p" => {
                    if !run.is_empty() {
                        run.line_break();
                    }
                    self.runs(n, run, depth);
                }
                "tcPr" => {}
                _ if n.is_element() => self.cell(n, run, depth + 1),
                _ => {}
            }
        }
    }

    fn close_lists(&mut self, keep: usize) {
        while self.lists.len() > keep {
            let tag = self.lists.pop().unwrap();
            self.doc.block(&format!("</li></{tag}>\n"), "");
        }
    }

    fn paragraph(&mut self, p: Node) {
        let mut run = Run::default();
        self.runs(p, &mut run, 0);
        if run.is_empty() {
            return;
        }
        let props = child(&p, "pPr");
        let prop = |name: &str| props.and_then(|p| child(&p, name));
        let value = |name: &str| prop(name).and_then(|n| attr(&n, "val").map(str::to_owned));
        let level = value("outlineLvl").and_then(|l| l.parse::<u8>().ok()).filter(|l| *l < 6).map(|l| l + 1);
        let level = level.or_else(|| self.headings.get(&value("pStyle")?).copied());
        let html = run.html();
        if let Some(level) = level {
            self.close_lists(0);
            return self.doc.heading(level, &html, &run.plain);
        }
        let list = prop("numPr").and_then(|n| {
            let id = child(&n, "numId").and_then(|i| attr(&i, "val")).filter(|i| *i != "0")?;
            Some((id.to_owned(), child(&n, "ilvl").and_then(|i| attr(&i, "val")).unwrap_or("0").to_owned()))
        });
        if let Some(list) = list {
            let depth = list.1.parse::<usize>().unwrap_or(0).min(8) + 1;
            let tag = if self.numbered.get(&list).copied().unwrap_or(false) { "ol" } else { "ul" };
            self.close_lists(depth);
            if self.lists.len() == depth {
                self.doc.block("</li><li>", "");
            }
            while self.lists.len() < depth {
                self.doc.block(&format!("<{tag}><li>"), "");
                self.lists.push(tag);
            }
            return self.doc.block(&html, &run.plain);
        }
        self.close_lists(0);
        let style = match value("jc").as_deref() {
            Some("center") => "text-align:center;text-indent:0",
            Some("right" | "end") => "text-align:right",
            _ => "",
        };
        self.doc.paragraph(&html, &run.plain, style);
    }

    fn runs(&mut self, parent: Node, out: &mut Run, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        for n in parent.children() {
            match n.tag_name().name() {
                "r" => self.run(n, out),
                "hyperlink" => {
                    let target = attr(&n, "id").and_then(|id| self.links.get(id)).filter(|t| web_link(t)).cloned();
                    if let Some(t) = &target {
                        out.html += &format!("<a href=\"{}\">", escape(t));
                    }
                    self.runs(n, out, depth + 1);
                    if target.is_some() {
                        out.html += "</a>";
                    }
                }
                "ins" | "smartTag" | "sdt" | "sdtContent" | "fldSimple" | "customXml" | "moveTo" => self.runs(n, out, depth + 1),
                _ => {}
            }
        }
    }

    fn run(&mut self, r: Node, out: &mut Run) {
        let props = child(&r, "rPr");
        let is = |name: &str| props.and_then(|p| child(&p, name)).is_some_and(|n| !matches!(attr(&n, "val"), Some("0" | "false" | "none")));
        if is("vanish") {
            return;
        }
        let mut tags = Vec::new();
        if is("b") {
            tags.push("b");
        }
        if is("i") {
            tags.push("i");
        }
        match props.and_then(|p| child(&p, "vertAlign")).and_then(|v| attr(&v, "val")) {
            Some("superscript") => tags.push("sup"),
            Some("subscript") => tags.push("sub"),
            _ => {}
        }
        for n in r.children() {
            match n.tag_name().name() {
                "t" => out.push(n.text().unwrap_or(""), &tags),
                "tab" => out.push(" ", &[]),
                "noBreakHyphen" => out.push("\u{2011}", &[]),
                "br" | "cr" if attr(&n, "type").is_none() => out.line_break(),
                "footnoteReference" | "endnoteReference" => {
                    let key = format!("{}{}", n.tag_name().name().trim_end_matches("Reference"), attr(&n, "id").unwrap_or(""));
                    if let Some(note) = self.notes.get(&key) {
                        out.html += &self.doc.note(&note.html());
                    }
                }
                "drawing" | "pict" | "object" => self.picture(n, out),
                "AlternateContent" => {
                    if let Some(c) = child(&n, "Choice").or_else(|| child(&n, "Fallback")) {
                        self.picture(c, out);
                    }
                }
                _ => {}
            }
        }
    }

    fn picture(&mut self, n: Node, out: &mut Run) {
        for p in n.descendants() {
            let id = match p.tag_name().name() {
                "blip" => attr(&p, "embed"),
                "imagedata" => attr(&p, "id"),
                _ => None,
            };
            let Some(target) = id.and_then(|id| self.links.get(id)) else { continue };
            let name = resolve_zip_path("word", target);
            if let Some(bytes) = self.package.bytes(&name, MAX_COVER_BYTES) {
                out.html += &self.doc.image(bytes);
            }
        }
    }
}

// ── ODT ──────────────────────────────────────────────────────────────────

pub fn odt_metadata(path: &Path) -> Result<Metadata> {
    let mut p = Package::open(path, "odt")?;
    if p.zip.by_name("content.xml").is_err() {
        return Err(Error::corrupt("odt", "not an OpenDocument text"));
    }
    Ok(p.text("meta.xml", MAX_META_BYTES).map(|x| properties(&x, &["initial-creator", "creator"], "keyword")).unwrap_or_default())
}

#[derive(Clone, Copy, Default)]
struct Look {
    bold: bool,
    italic: bool,
    sup: bool,
    sub: bool,
    align: &'static str,
}

struct Odt<'p> {
    package: &'p mut Package,
    doc: Document,
    looks: HashMap<String, Look>,
}

pub fn read_odt(path: &Path) -> Result<Document> {
    let metadata = odt_metadata(path)?;
    let mut package = Package::open(path, "odt")?;
    let content = package.required("content.xml")?;
    let styles = package.text("styles.xml", MAX_META_BYTES).unwrap_or_default();
    let xml = package.parse(&content)?;
    let mut looks = HashMap::new();
    if let Ok(s) = Xml::parse(&styles) {
        odt_looks(&s, &mut looks);
    }
    odt_looks(&xml, &mut looks);
    let mut d = Odt { package: &mut package, doc: Document::new(metadata), looks };
    if let Some(body) = xml.descendants().find(|n| n.tag_name().name() == "text" && n.parent().is_some_and(|p| p.tag_name().name() == "body")) {
        d.blocks(body, 0);
    }
    Ok(d.doc)
}

fn odt_looks(x: &Xml, out: &mut HashMap<String, Look>) {
    for s in x.descendants().filter(|n| n.tag_name().name() == "style") {
        let Some(name) = attr(&s, "name") else { continue };
        let mut look = attr(&s, "parent-style-name").and_then(|p| out.get(p)).copied().unwrap_or_default();
        if let Some(t) = child(&s, "text-properties") {
            if let Some(w) = attr(&t, "font-weight") {
                look.bold = w == "bold" || w.parse::<u32>().is_ok_and(|w| w >= 600);
            }
            if let Some(i) = attr(&t, "font-style") {
                look.italic = i != "normal";
            }
            if let Some(p) = attr(&t, "text-position") {
                look.sup = p.starts_with("super") || p.split('%').next().and_then(|n| n.parse::<i32>().ok()).is_some_and(|n| n > 0);
                look.sub = p.starts_with("sub") || p.starts_with('-');
            }
        }
        match child(&s, "paragraph-properties").and_then(|p| attr(&p, "text-align")) {
            Some("center") => look.align = "text-align:center;text-indent:0",
            Some("end" | "right") => look.align = "text-align:right",
            Some(_) => look.align = "",
            None => {}
        }
        out.insert(name.to_owned(), look);
    }
}

impl Odt<'_> {
    fn look(&self, n: &Node) -> Look {
        attr(n, "style-name").and_then(|s| self.looks.get(s)).copied().unwrap_or_default()
    }

    fn blocks(&mut self, parent: Node, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        for n in parent.children() {
            match n.tag_name().name() {
                "h" => {
                    let mut run = Run::default();
                    // A heading is bold already: only its italics count.
                    self.inline(n, &mut run, Look { bold: false, ..self.look(&n) }, 0);
                    let level = attr(&n, "outline-level").and_then(|l| l.parse().ok()).unwrap_or(1);
                    if !run.is_empty() {
                        self.doc.heading(level, &run.html(), &run.plain);
                    }
                }
                "p" => {
                    let look = self.look(&n);
                    let mut run = Run::default();
                    self.inline(n, &mut run, look, 0);
                    if run.is_empty() {
                        continue;
                    }
                    if attr(&n, "style-name") == Some("Title") {
                        self.doc.heading(1, &run.html(), &run.plain);
                    } else {
                        self.doc.paragraph(&run.html(), &run.plain, look.align);
                    }
                }
                "list" => {
                    self.doc.block("<ul>", "");
                    for item in n.children().filter(|n| matches!(n.tag_name().name(), "list-item" | "list-header")) {
                        self.doc.block("<li>", "");
                        self.blocks(item, depth + 1);
                        self.doc.block("</li>", "");
                    }
                    self.doc.block("</ul>\n", "");
                }
                "table" => {
                    self.doc.block("<table>", "");
                    for row in n.descendants().filter(|r| r.tag_name().name() == "table-row") {
                        // Rows of a table inside this one are part of their cell.
                        if row.ancestors().skip(1).find(|a| a.tag_name().name() == "table") != Some(n) {
                            continue;
                        }
                        self.doc.block("<tr>", "");
                        for cell in row.children().filter(|c| c.tag_name().name() == "table-cell") {
                            let mut run = Run::default();
                            for p in cell.descendants().filter(|p| matches!(p.tag_name().name(), "p" | "h")) {
                                if !run.is_empty() {
                                    run.line_break();
                                }
                                self.inline(p, &mut run, self.look(&p), 0);
                            }
                            self.doc.block(&format!("<td{}>{}</td>", columns(attr(&cell, "number-columns-spanned")), run.html()), &run.plain);
                        }
                        self.doc.block("</tr>", "");
                    }
                    self.doc.block("</table>\n", "");
                }
                // The written-out contents repeat what the reader already has.
                "table-of-content" | "tracked-changes" | "sequence-decls" | "forms" => {}
                _ if n.is_element() => self.blocks(n, depth + 1),
                _ => {}
            }
        }
    }

    fn inline(&mut self, parent: Node, out: &mut Run, look: Look, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        let mut tags = Vec::new();
        for (on, tag) in [(look.bold, "b"), (look.italic, "i"), (look.sup, "sup"), (look.sub, "sub")] {
            if on {
                tags.push(tag);
            }
        }
        for n in parent.children() {
            if n.is_text() {
                // Line breaks in the file are just spaces.
                let t = n.text().unwrap_or("").replace(['\n', '\r', '\t'], " ");
                out.push(&t, &tags);
                continue;
            }
            match n.tag_name().name() {
                "span" => {
                    let own = self.look(&n);
                    let look = Look { bold: look.bold || own.bold, italic: look.italic || own.italic, sup: own.sup, sub: own.sub, align: "" };
                    self.inline(n, out, look, depth + 1);
                }
                "s" => out.push(&" ".repeat(attr(&n, "c").and_then(|c| c.parse().ok()).unwrap_or(1).min(40)), &[]),
                "tab" => out.push(" ", &[]),
                "line-break" => out.line_break(),
                "a" => {
                    let href = attr(&n, "href").filter(|h| web_link(h));
                    if let Some(h) = href {
                        out.html += &format!("<a href=\"{}\">", escape(h));
                    }
                    self.inline(n, out, look, depth + 1);
                    if href.is_some() {
                        out.html += "</a>";
                    }
                }
                "note" => {
                    let mut note = Run::default();
                    if let Some(body) = child(&n, "note-body") {
                        for p in body.children().filter(|p| p.is_element()) {
                            if !note.is_empty() {
                                note.line_break();
                            }
                            self.inline(p, &mut note, Look::default(), depth + 1);
                        }
                    }
                    if !note.is_empty() {
                        out.html += &self.doc.note(&note.html());
                    }
                }
                "image" => {
                    let bytes = attr(&n, "href").and_then(|h| self.package.bytes(&resolve_zip_path("", h), MAX_COVER_BYTES));
                    if let Some(bytes) = bytes {
                        out.html += &self.doc.image(bytes);
                    }
                }
                "annotation" | "annotation-end" | "tracked-changes" | "bookmark" => {}
                "frame" => {
                    // The same picture can come in several kinds: one is enough.
                    let before = out.html.len();
                    for c in n.children().filter(|c| c.is_element()) {
                        self.inline_one(c, out, look, depth + 1);
                        if out.html.len() > before {
                            break;
                        }
                    }
                }
                _ => self.inline(n, out, look, depth + 1),
            }
        }
    }

    /// One child of a frame: an image, or a box with text.
    fn inline_one(&mut self, n: Node, out: &mut Run, look: Look, depth: usize) {
        if n.tag_name().name() == "image" {
            let bytes = attr(&n, "href").and_then(|h| self.package.bytes(&resolve_zip_path("", h), MAX_COVER_BYTES));
            if let Some(bytes) = bytes {
                out.html += &self.doc.image(bytes);
            }
        } else {
            self.inline(n, out, look, depth);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn package(files: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let f = tempfile::NamedTempFile::new().unwrap();
        let mut zip = zip::ZipWriter::new(f.reopen().unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
        f
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n000000000000";

    #[test]
    fn word_documents() {
        let document = r#"<w:document xmlns:w="w" xmlns:r="r" xmlns:a="a"><w:body>
<w:p><w:pPr><w:pStyle w:val="T1"/></w:pPr><w:r><w:t>Uno</w:t></w:r></w:p>
<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Ne</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>gro </w:t></w:r><w:r><w:rPr><w:b w:val="0"/><w:i/></w:rPr><w:t>a &lt; b</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r></w:p>
<w:p><w:hyperlink r:id="L"><w:r><w:t>web</w:t></w:r></w:hyperlink><w:hyperlink r:id="J"><w:r><w:t>bad</w:t></w:r></w:hyperlink><w:del><w:r><w:delText>gone</w:delText></w:r></w:del></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="5"/></w:numPr></w:pPr><w:r><w:t>one</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="5"/></w:numPr></w:pPr><w:r><w:t>in</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="5"/></w:numPr></w:pPr><w:r><w:t>two</w:t></w:r></w:p>
<w:p><w:r><w:drawing><a:blip r:embed="I"/></w:drawing></w:r></w:p>
<w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>y</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:r><w:t>Capítulo 2</w:t></w:r></w:p></w:body></w:document>"#;
        let f = package(&[
            ("word/document.xml", document.as_bytes()),
            ("word/styles.xml", br#"<w:styles xmlns:w="w"><w:style w:styleId="T1"><w:name w:val="heading 1"/></w:style></w:styles>"#),
            ("word/numbering.xml", br#"<w:n xmlns:w="w"><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum><w:num w:numId="5"><w:abstractNumId w:val="1"/></w:num></w:n>"#),
            ("word/_rels/document.xml.rels", br#"<R><r Id="L" Target="https://a.b/?x=1&amp;y"/><r Id="J" Target="javascript:alert(1)"/><r Id="I" Target="media/a.png"/></R>"#),
            ("word/footnotes.xml", br#"<w:f xmlns:w="w"><w:footnote w:id="2"><w:p><w:r><w:t>Nota</w:t></w:r></w:p></w:footnote></w:f>"#),
            ("word/media/a.png", PNG),
            ("docProps/core.xml", br#"<c xmlns:dc="dc"><dc:title>Libro</dc:title><dc:creator>Ana Paz</dc:creator></c>"#),
        ]);
        let d = read_docx(f.path()).unwrap();
        let s = format!("{d:?}").replace("\\\"", "'");
        assert_eq!((d.metadata.title.as_deref(), d.stats().chapters, d.stats().images), (Some("Libro"), 2, 1));
        for part in [
            "<h1 id='h0'>Uno</h1>",
            "<b>Negro </b><i>a &lt; b</i><a epub:type='noteref'",
            "<a href='https://a.b/?x=1&amp;y'>web</a>bad",
            "<ol><li>one<ul><li>in</li></ul>\\n</li><li>two</li></ol>",
            "<img src='i0.png'",
            "<tr><td colspan='2'>x</td><td>y</td></tr>",
            "Capítulo 2</h1>",
            "Nota",
        ] {
            assert!(s.contains(part), "missing {part} in {s}");
        }
        assert!(!s.contains("gone") && !s.contains("<a href='javascript"));
        check_xml(&d);
    }

    #[test]
    fn opendocument_texts() {
        let content = r#"<o:document-content xmlns:o="o" xmlns:t="t" xmlns:s="s" xmlns:f="f" xmlns:d="d" xmlns:x="x" xmlns:tb="tb">
<o:automatic-styles><s:style s:name="B"><s:text-properties f:font-weight="bold"/></s:style><s:style s:name="C"><s:paragraph-properties f:text-align="center"/></s:style></o:automatic-styles>
<o:body><o:text><t:table-of-content><t:p>repeated</t:p></t:table-of-content><t:h t:outline-level="1">Uno</t:h>
<t:p>a <t:span t:style-name="B">b</t:span><t:s t:c="2"/>c<t:note><t:note-citation>1</t:note-citation><t:note-body><t:p>Nota</t:p></t:note-body></t:note></t:p>
<t:p t:style-name="C">mid</t:p><t:list><t:list-item><t:p>one</t:p></t:list-item></t:list>
<t:p><d:frame><d:image x:href="Pictures/a.png"/><d:image x:href="Pictures/a.png"/></d:frame></t:p>
<tb:table><tb:table-row><tb:table-cell><t:p>x</t:p></tb:table-cell></tb:table-row></tb:table></o:text></o:body></o:document-content>"#;
        let f = package(&[
            ("content.xml", content.as_bytes()),
            ("meta.xml", br#"<m xmlns:dc="dc" xmlns:meta="m"><dc:title>Libro</dc:title><meta:initial-creator>Ana Paz</meta:initial-creator></m>"#),
            ("Pictures/a.png", PNG),
        ]);
        let d = read_odt(f.path()).unwrap();
        let s = format!("{d:?}").replace("\\\"", "'");
        assert_eq!((d.metadata.authors.as_slice(), d.stats().images), (&["Ana Paz".to_owned()][..], 1));
        for part in [">Uno</h1>", "a <b>b</b>  c<a epub:type", "text-align:center;text-indent:0'>mid", "<ul><li><p>one</p>", "<tr><td>x</td></tr>", "Nota"] {
            assert!(s.contains(part), "missing {part} in {s}");
        }
        assert!(!s.contains("repeated") && s.matches("<img").count() == 1, "{s}");
        check_xml(&d);
    }

    /// Every page of the book made is valid XML.
    fn check_xml(d: &Document) {
        let mut zip = ZipArchive::new(std::io::Cursor::new(d.to_epub().unwrap())).unwrap();
        for i in 0..zip.len() {
            let f = zip.by_index(i).unwrap();
            if f.name().unwrap().ends_with(".xhtml") {
                let s = String::from_utf8(read_limited(f, MAX_META_BYTES).unwrap()).unwrap();
                Xml::parse(&s).unwrap_or_else(|e| panic!("{e}: {s}"));
            }
        }
    }

    #[test]
    fn other_zips_are_refused() {
        let f = package(&[("a.txt", b"x")]);
        assert!(read_docx(f.path()).is_err() && read_odt(f.path()).is_err());
    }
}
