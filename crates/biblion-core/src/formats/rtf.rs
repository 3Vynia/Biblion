//! Rich Text Format. A flat stream of groups and control words, read in one
//! pass: text with bold, italics, headings, footnotes, pictures and tables
//! (as plain rows).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use encoding_rs::Encoding;

use super::document::{escape, Document};
use crate::{Error, Result};

const MAX_BYTES: u64 = 256 * 1024 * 1024;

pub fn read(path: &Path) -> Result<Document> {
    parse(&super::read_file(path, MAX_BYTES)?)
}

/// What the text of a group is for.
#[derive(Clone, Copy, PartialEq, Default)]
enum Dest {
    #[default]
    Body,
    Skip,
    Fonts,
    Styles,
    Picture,
    Title,
    Author,
}

#[derive(Clone, Default)]
struct State {
    dest: Dest,
    bold: bool,
    italic: bool,
    sup: bool,
    sub: bool,
    hidden: bool,
    font: i32,
    /// How many fallback characters follow each `\u`.
    fallback: usize,
    note: bool,
}

#[derive(Default)]
struct Text {
    html: String,
    plain: String,
    open: &'static [&'static str],
}

impl Text {
    fn close(&mut self) {
        for tag in self.open.iter().rev() {
            self.html += &format!("</{tag}>");
        }
        self.open = &[];
    }

    fn push(&mut self, s: &str, st: &State) {
        let tags: &'static [&'static str] = match (st.bold, st.italic, st.sup, st.sub) {
            (_, _, true, _) => &["sup"],
            (_, _, _, true) => &["sub"],
            (true, true, ..) => &["b", "i"],
            (true, false, ..) => &["b"],
            (false, true, ..) => &["i"],
            _ => &[],
        };
        if tags != self.open {
            self.close();
            for tag in tags {
                self.html += &format!("<{tag}>");
            }
            self.open = tags;
        }
        self.html += &escape(s);
        self.plain += s;
    }

    fn raw(&mut self, html: &str) {
        self.close();
        self.html += html;
    }

    fn take(&mut self) -> (String, String) {
        self.close();
        (std::mem::take(&mut self.html), std::mem::take(&mut self.plain))
    }
}

fn charset(n: i32) -> Option<&'static Encoding> {
    Some(match n {
        0 => encoding_rs::WINDOWS_1252,
        77 => encoding_rs::MACINTOSH,
        128 => encoding_rs::SHIFT_JIS,
        129 => encoding_rs::EUC_KR,
        134 => encoding_rs::GBK,
        136 => encoding_rs::BIG5,
        161 => encoding_rs::WINDOWS_1253,
        162 => encoding_rs::WINDOWS_1254,
        163 => encoding_rs::WINDOWS_1258,
        177 => encoding_rs::WINDOWS_1255,
        178 => encoding_rs::WINDOWS_1256,
        186 => encoding_rs::WINDOWS_1257,
        204 => encoding_rs::WINDOWS_1251,
        222 => encoding_rs::WINDOWS_874,
        238 => encoding_rs::WINDOWS_1250,
        _ => return None,
    })
}

fn code_page(n: i32) -> Option<&'static Encoding> {
    match n {
        10000 => Some(encoding_rs::MACINTOSH),
        65001 => Some(encoding_rs::UTF_8),
        932 => Some(encoding_rs::SHIFT_JIS),
        936 => Some(encoding_rs::GBK),
        949 => Some(encoding_rs::EUC_KR),
        950 => Some(encoding_rs::BIG5),
        n => Encoding::for_label(format!("windows-{n}").as_bytes()),
    }
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    doc: Document,
    stack: Vec<State>,
    st: State,
    /// Bytes waiting to be decoded together (double-byte characters).
    bytes: Vec<u8>,
    surrogate: Option<u16>,
    skip: usize,
    default: &'static Encoding,
    fonts: HashMap<i32, &'static Encoding>,
    styles: HashMap<i32, u8>,
    style: i32,
    style_name: String,
    /// Heading level of the current paragraph, by style or outline.
    level: Option<u8>,
    align: &'static str,
    body: Text,
    note: Text,
    picture: Vec<u8>,
    nibble: Option<u8>,
    title: String,
    author: String,
}

fn parse(d: &[u8]) -> Result<Document> {
    if !d.starts_with(b"{\\rtf") {
        return Err(Error::corrupt("rtf", "not an RTF file"));
    }
    let mut r = Reader {
        d,
        at: 0,
        doc: Document::default(),
        stack: Vec::new(),
        st: State { fallback: 1, ..Default::default() },
        bytes: Vec::new(),
        surrogate: None,
        skip: 0,
        default: encoding_rs::WINDOWS_1252,
        fonts: HashMap::new(),
        styles: HashMap::new(),
        style: 0,
        style_name: String::new(),
        level: None,
        align: "",
        body: Text::default(),
        note: Text::default(),
        picture: Vec::new(),
        nibble: None,
        title: String::new(),
        author: String::new(),
    };
    r.run();
    let (title, author) = (r.title.trim().to_owned(), r.author.trim().to_owned());
    r.doc.metadata.title = (!title.is_empty()).then_some(title);
    r.doc.metadata.authors = if author.is_empty() { Vec::new() } else { vec![author] };
    Ok(r.doc)
}

impl Reader<'_> {
    fn run(&mut self) {
        let skipped: HashSet<&str> = [
            "colortbl", "header", "headerl", "headerr", "headerf", "footer", "footerl", "footerr", "footerf", "comment", "annotation", "object",
            "nonshppict", "fldinst", "listtable", "listoverridetable", "revtbl", "rsidtbl", "generator", "xe", "tc", "pntext", "operator", "company",
            "subject", "keywords", "doccomm", "category", "manager", "creatim", "revtim", "printim", "themedata", "datastore", "latentstyles",
            "bkmkstart", "bkmkend", "filetbl", "pgdsctbl", "picprop", "sp",
        ]
        .into();
        while self.at < self.d.len() {
            let c = self.d[self.at];
            self.at += 1;
            match c {
                b'{' => {
                    self.decode();
                    // Deep nesting only comes from broken or hostile files.
                    if self.stack.len() > 4096 {
                        break;
                    }
                    self.stack.push(self.st.clone());
                    self.skip = 0;
                }
                b'}' => {
                    self.decode();
                    self.end_group();
                }
                b'\\' => self.control(&skipped),
                b'\r' | b'\n' => {}
                c => self.byte(c),
            }
        }
        self.decode();
        self.paragraph();
    }

    fn end_group(&mut self) {
        let before = self.st.clone();
        let Some(st) = self.stack.pop() else { return };
        self.st = st;
        self.skip = 0;
        match before.dest {
            Dest::Picture if self.st.dest != Dest::Picture => {
                let bytes = std::mem::take(&mut self.picture);
                self.nibble = None;
                let img = self.doc.image(bytes);
                if !img.is_empty() {
                    self.body.raw(&img);
                }
            }
            Dest::Styles => {
                let name = self.style_name.trim_matches([';', ' ']).to_lowercase();
                let level = ["heading ", "título ", "titulo ", "überschrift ", "titre "].iter().find_map(|p| name.strip_prefix(p)?.parse::<u8>().ok());
                if let Some(level) = level.or((name == "title").then_some(1)) {
                    self.styles.insert(self.style, level);
                }
                self.style_name.clear();
            }
            _ => {}
        }
        if before.note && !self.st.note {
            let (html, plain) = self.note.take();
            if !plain.trim().is_empty() {
                let mark = self.doc.note(html.trim());
                self.body.raw(&mark);
            }
        }
    }

    fn control(&mut self, skipped: &HashSet<&str>) {
        let Some(&c) = self.d.get(self.at) else { return };
        if !c.is_ascii_alphabetic() {
            self.at += 1;
            match c {
                b'\'' => {
                    let hex = self.d.get(self.at..self.at + 2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
                    self.at += 2;
                    if let Some(b) = hex {
                        self.byte(b);
                    }
                }
                b'*' => {
                    // "Ignore this group unless you know it": we know one.
                    self.decode();
                    if !self.d[self.at..].starts_with(b"\\shppict") {
                        self.st.dest = Dest::Skip;
                    }
                }
                b'~' => self.text("\u{a0}"),
                b'_' => self.text("\u{2011}"),
                b'\r' | b'\n' => self.paragraph(),
                b'\\' | b'{' | b'}' => self.byte(c),
                _ => {}
            }
            return;
        }
        let start = self.at;
        while self.d.get(self.at).is_some_and(u8::is_ascii_alphabetic) {
            self.at += 1;
        }
        let word = std::str::from_utf8(&self.d[start..self.at]).unwrap_or("");
        let start = self.at;
        if self.d.get(self.at) == Some(&b'-') {
            self.at += 1;
        }
        while self.d.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        let n: Option<i32> = std::str::from_utf8(&self.d[start..self.at]).ok().and_then(|s| s.parse().ok());
        if self.d.get(self.at) == Some(&b' ') {
            self.at += 1;
        }
        self.decode();
        let on = n != Some(0);
        match word {
            "bin" => {
                let end = self.at.saturating_add(n.unwrap_or(0).max(0) as usize).min(self.d.len());
                if self.st.dest == Dest::Picture {
                    self.picture.extend_from_slice(&self.d[self.at..end]);
                }
                self.at = end;
            }
            "u" => {
                self.unicode(n.unwrap_or(0) as u16);
                self.skip = self.st.fallback;
            }
            "uc" => self.st.fallback = n.unwrap_or(1).clamp(0, 8) as usize,
            "ansicpg" => self.default = n.and_then(code_page).unwrap_or(self.default),
            "mac" => self.default = encoding_rs::MACINTOSH,
            "fonttbl" => self.st.dest = Dest::Fonts,
            "stylesheet" => self.st.dest = Dest::Styles,
            "pict" if self.st.dest == Dest::Body => {
                self.st.dest = Dest::Picture;
                self.picture.clear();
            }
            "title" if self.st.dest == Dest::Skip => self.st.dest = Dest::Title,
            "author" if self.st.dest == Dest::Skip => self.st.dest = Dest::Author,
            "info" => self.st.dest = Dest::Skip,
            "footnote" => {
                self.st.note = true;
                (self.st.bold, self.st.italic, self.st.sup, self.st.sub) = (false, false, false, false);
            }
            w if skipped.contains(w) => self.st.dest = Dest::Skip,
            "f" => self.st.font = n.unwrap_or(0),
            "fcharset" => {
                if let Some(e) = n.and_then(charset) {
                    self.fonts.insert(self.st.font, e);
                }
            }
            "s" => {
                self.style = n.unwrap_or(0);
                if self.st.dest == Dest::Body {
                    self.level = self.styles.get(&self.style).copied();
                }
            }
            "outlinelevel" if self.st.dest == Dest::Body => self.level = n.filter(|n| (0..6).contains(n)).map(|n| n as u8 + 1),
            "pard" => (self.level, self.align) = (None, ""),
            "qc" => self.align = "text-align:center;text-indent:0",
            "qr" => self.align = "text-align:right",
            "plain" => (self.st.bold, self.st.italic, self.st.sup, self.st.sub, self.st.hidden) = (false, false, false, false, false),
            "b" => self.st.bold = on,
            "i" => self.st.italic = on,
            "super" => (self.st.sup, self.st.sub) = (on, false),
            "sub" => (self.st.sup, self.st.sub) = (false, on),
            "nosupersub" => (self.st.sup, self.st.sub) = (false, false),
            "v" => self.st.hidden = on,
            "par" | "sect" | "page" | "row" => self.paragraph(),
            "line" => {
                if self.visible() {
                    let text = if self.st.note { &mut self.note } else { &mut self.body };
                    text.raw("<br/>");
                    text.plain.push(' ');
                }
            }
            "tab" => self.text(" "),
            "cell" => self.text(" \u{2003}"),
            "emdash" => self.text("—"),
            "endash" => self.text("–"),
            "lquote" => self.text("‘"),
            "rquote" => self.text("’"),
            "ldblquote" => self.text("“"),
            "rdblquote" => self.text("”"),
            "bullet" => self.text("•"),
            "emspace" | "enspace" => self.text("\u{2003}"),
            _ => {}
        }
    }

    fn visible(&self) -> bool {
        self.st.dest == Dest::Body && !self.st.hidden
    }

    /// One byte of text, kept until the run ends.
    fn byte(&mut self, b: u8) {
        if self.st.dest == Dest::Picture {
            if let Some(v) = (b as char).to_digit(16) {
                match self.nibble.take() {
                    Some(h) => self.picture.push(h << 4 | v as u8),
                    None => self.nibble = Some(v as u8),
                }
            }
        } else if self.skip > 0 {
            self.skip -= 1;
        } else if self.st.dest != Dest::Skip {
            self.bytes.push(b);
        }
    }

    fn decode(&mut self) {
        if self.bytes.is_empty() {
            return;
        }
        let bytes = std::mem::take(&mut self.bytes);
        let encoding = self.fonts.get(&self.st.font).copied().unwrap_or(self.default);
        let s = encoding.decode_without_bom_handling(&bytes).0;
        self.text(&s);
    }

    fn unicode(&mut self, unit: u16) {
        let units = match self.surrogate.take() {
            Some(high) => vec![high, unit],
            None if (0xd800..0xdc00).contains(&unit) => {
                self.surrogate = Some(unit);
                return;
            }
            None => vec![unit],
        };
        self.text(&String::from_utf16_lossy(&units));
    }

    fn text(&mut self, s: &str) {
        match self.st.dest {
            Dest::Body if !self.st.hidden => {
                let st = self.st.clone();
                if st.note { &mut self.note } else { &mut self.body }.push(s, &st);
            }
            Dest::Styles => self.style_name += s,
            Dest::Title => self.title += s,
            Dest::Author => self.author += s,
            _ => {}
        }
    }

    fn paragraph(&mut self) {
        if self.st.dest != Dest::Body {
            return;
        }
        if self.st.note {
            self.note.push(" ", &State::default());
            return;
        }
        let (html, plain) = self.body.take();
        if plain.trim().is_empty() && !html.contains("<img") {
            return;
        }
        match self.level {
            Some(level) => self.doc.heading(level, &html, &plain),
            None => self.doc.paragraph(&html, &plain, self.align),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(rtf: &[u8]) -> (String, Document) {
        let doc = parse(rtf).unwrap();
        (format!("{doc:?}"), doc)
    }

    #[test]
    fn styles_accents_notes_and_metadata() {
        let rtf = br#"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\fnil\fcharset0 Arial;}{\f1\fnil\fcharset204 Arial Cyr;}}
{\stylesheet{\s0 Normal;}{\s1 heading 1;}}{\info{\title El ni\'f1o}{\author Ana Paz}{\company Nobody}}
{\header Page header}\pard\s1 Uno\par
\pard Coraz\'f3n {\b fuerte} y {\i suave}\u8212 -fin{\footnote\pard Una {\i nota}.}.\par
{\f1\'cf\'f0\'e8\'e2\'e5\'f2}\par {\v hidden}\{llaves\}\par
\pard\qc Centro\par}"#;
        let (s, doc) = text(rtf);
        assert_eq!((doc.metadata.title.as_deref(), doc.metadata.authors.as_slice()), (Some("El niño"), &["Ana Paz".to_owned()][..]));
        assert!(s.contains("<h1 id=\\\"h0\\\">Uno</h1>"), "{s}");
        assert!(s.contains("Corazón <b>fuerte</b> y <i>suave</i>—fin"), "{s}");
        assert!(s.contains("Una <i>nota</i>."), "{s}");
        assert!(s.contains("Привет") && s.contains("{llaves}") && s.contains("text-align:center"), "{s}");
        assert!(!s.contains("hidden") && !s.contains("Page header") && !s.contains("Nobody") && !s.contains("Arial"), "{s}");
    }

    #[test]
    fn pictures_and_broken_files() {
        let (s, doc) = text(b"{\\rtf1 a{\\*\\shppict{\\pict\\pngblip 89504e470d0a1a0a00}}{\\nonshppict{\\pict\\wmetafile8 0102}}b\\par}");
        assert_eq!(doc.stats().images, 1);
        assert!(s.contains("a<img") && s.contains("/>b"), "{s}");
        let whole: &[u8] = br"{\rtf1{\fonttbl{\f0 A;}}\u-10179?\u-8704?{\b x}\'e9\bin5 abc";
        for end in 5..whole.len() {
            let _ = parse(&whole[..end]);
        }
        assert!(format!("{:?}", parse(whole).unwrap()).contains('😀'));
        assert!(parse(&[b"{\\rtf1 ".as_slice(), &b"{".repeat(100_000)].concat()).is_ok());
        assert!(parse(b"PK").is_err());
    }
}
