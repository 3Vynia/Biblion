use std::io::Read;
use std::path::Path;

use crate::Metadata;

/// Entry names of a zip (skips undecodable names).
pub fn zip_names<R: std::io::Read + std::io::Seek>(zip: &zip::ZipArchive<R>) -> Vec<String> {
    zip.file_names().filter_map(|r| r.ok()).map(|c| c.into_owned()).collect()
}

/// Reads at most `limit` bytes from a reader.
pub fn read_limited<R: Read>(r: R, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    r.take(limit + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > limit {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "entry too large"));
    }
    Ok(buf)
}

pub fn is_image_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp"].iter().any(|e| lower.ends_with(e))
}

/// Checks the magic bytes of a supported image.
pub fn looks_like_image(b: &[u8]) -> bool {
    b.starts_with(&[0xFF, 0xD8, 0xFF])
        || b.starts_with(b"\x89PNG")
        || b.starts_with(b"GIF8")
        || (b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP")
        || b.starts_with(b"BM")
}

/// "Natural" order: `page2` < `page10`. Case-insensitive.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().copied().filter(|c| c.is_ascii_digit()) {
                    na.push(c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().copied().filter(|c| c.is_ascii_digit()) {
                    nb.push(c);
                    bi.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                let ord = x.to_lowercase().cmp(y.to_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

/// Decodes `%20` and friends in resource paths.
pub fn percent_decode(s: &str) -> String {
    fn hex(b: u8) -> Option<u8> {
        (b as char).to_digit(16).map(|d| d as u8)
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Resolves `href` relative to `base_dir` inside a zip archive.
pub fn resolve_zip_path(base_dir: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or("");
    let href = percent_decode(href);
    let mut parts: Vec<&str> = if href.starts_with('/') {
        Vec::new()
    } else {
        base_dir.split('/').filter(|p| !p.is_empty()).collect()
    };
    for seg in href.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// Strips HTML tags and collapses whitespace (for descriptions).
/// Plain text from a description that may be HTML. Paragraphs survive
/// (block tags and line breaks become blank lines); other runs of
/// whitespace collapse to one space.
pub fn strip_html(s: &str) -> String {
    const BLOCKS: &[&str] = &["p", "/p", "br", "br/", "div", "/div", "li", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "/blockquote"];
    let mut out = String::with_capacity(s.len());
    let mut tag = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let name = tag.trim().split_whitespace().next().unwrap_or("").to_ascii_lowercase();
                out.push(if BLOCKS.contains(&name.trim_end_matches('/')) || BLOCKS.contains(&name.as_str()) { '\n' } else { ' ' });
            }
            _ if in_tag => tag.push(c),
            _ => out.push(c),
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    out.split('\n').map(collapse_ws).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n")
}

pub fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_opt(v: &mut Option<String>) {
    if let Some(s) = v {
        let c = collapse_ws(s);
        *v = if c.is_empty() || c.eq_ignore_ascii_case("unknown") { None } else { Some(c) };
    }
}

pub fn normalize_metadata(m: &mut Metadata) {
    clean_opt(&mut m.title);
    clean_opt(&mut m.series);
    clean_opt(&mut m.publisher);
    clean_opt(&mut m.language);
    clean_opt(&mut m.isbn);
    clean_opt(&mut m.published);
    clean_opt(&mut m.subtitle);
    clean_opt(&mut m.rights);
    clean_opt(&mut m.source);
    clean_opt(&mut m.modified);
    if m.subtitle.is_some() && m.subtitle == m.title {
        m.subtitle = None;
    }
    for c in &mut m.contributors {
        c.name = collapse_ws(&c.name);
    }
    m.contributors.retain(|c| !c.name.is_empty() && !m.authors.iter().any(|a| a.eq_ignore_ascii_case(&c.name)));
    for i in &mut m.identifiers {
        i.value = collapse_ws(&i.value);
    }
    m.identifiers.retain(|i| !i.value.is_empty() && i.value.len() < 200);
    if let Some(d) = &m.description {
        let d = strip_html(d);
        m.description = if d.is_empty() { None } else { Some(d) };
    }
    let mut seen = std::collections::HashSet::new();
    m.authors = m
        .authors
        .iter()
        .flat_map(|a| split_authors(a))
        .filter(|a| !a.is_empty() && !a.eq_ignore_ascii_case("unknown"))
        .filter(|a| seen.insert(a.to_lowercase()))
        .collect();
    let mut seen = std::collections::HashSet::new();
    m.tags = m
        .tags
        .iter()
        .map(|t| collapse_ws(t))
        .filter(|t| !t.is_empty() && t.len() < 100)
        .filter(|t| seen.insert(t.to_lowercase()))
        .collect();
    if let Some(isbn) = &m.isbn {
        let digits: String = isbn.chars().filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x').collect();
        m.isbn = if digits.len() == 10 || digits.len() == 13 { Some(digits.to_uppercase()) } else { None };
    }
}

/// "A & B", "A; B", "A and B" → several authors. Does not split on commas
/// because "Last, First" is very common.
fn split_authors(s: &str) -> Vec<String> {
    let s = collapse_ws(s);
    s.split([';', '&'])
        .flat_map(|p| p.split(" and ").map(str::to_owned).collect::<Vec<_>>())
        .map(|p| p.trim().to_owned())
        .collect()
}

/// "01-10" → 1: the first of the chapters a file holds. Years are not
/// chapters ("1939-1945").
fn chapter_range(s: &str) -> Option<f64> {
    let (from, to) = s.split_once(['-', '–'])?;
    let number = |n: &str| (1..=4).contains(&n.len()).then(|| n.parse::<u32>().ok()).flatten();
    let (a, b) = (number(from)?, number(to)?);
    (a < b && !(is_year(from) && is_year(to))).then_some(f64::from(a))
}

/// "Leviatán - 01-10.pdf" is chapters 1 to 10 of Leviatán, and not a book
/// called "01-10" by someone called Leviatán.
pub fn fill_chapters(m: &mut Metadata, path: &Path) -> bool {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let name = parse_comic_name(stem);
    let last = name.title.split_whitespace().last().unwrap_or("");
    let (Some(series), Some(first)) = (name.series, chapter_range(last)) else { return false };
    if m.title.as_deref().is_none_or(|t| t.trim().is_empty()) {
        m.title = Some(format!("{series} {last}"));
    }
    if m.series.is_none() {
        m.series = Some(series);
        m.series_index = Some(first);
    }
    true
}

/// Fills in title/author from the path when missing: first the file name,
/// then the folder it sits in (`Author Name/Title.epub`).
pub fn fill_from_path(m: &mut Metadata, path: &Path) {
    if !fill_chapters(m, path) {
        fill_from_filename(m, path);
    }
    if m.authors.is_empty() {
        if let Some(a) = author_from_folder(path) {
            m.authors.push(a);
        }
    }
}

/// Comics rarely carry metadata, so their names are read closely: series,
/// number and year from "Crossed - Badlands 012 [scan group].cbr",
/// "Solo Leveling v03", "Crossed #12 (2011)" or "Crossed Annual 2013", and
/// the authors from a folder named "Badlands (Garth Ennis y Jacen Burrows)".
/// What the file itself says (ComicInfo.xml) always wins.
pub fn fill_comic_from_path(m: &mut Metadata, path: &Path) {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let name = parse_comic_name(stem);
    if m.title.as_deref().is_none_or(|t| t.trim().is_empty()) {
        m.title = Some(name.title.clone());
    }
    // "One Piece/Tomo 07.cbz": the number is in the name, the series is the folder.
    let series = name.series.or_else(|| name.number.and(series_folder(path)));
    if m.series.is_none() && series.is_some() {
        m.series = series;
        m.series_index = name.number;
    }
    if m.published.is_none() {
        m.published = name.year;
    }
    if m.authors.is_empty() {
        m.authors = authors_in_folder(path);
    }
    if m.authors.is_empty() {
        if let Some(a) = author_from_folder(path) {
            m.authors.push(a);
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct ComicName {
    pub title: String,
    pub series: Option<String>,
    pub number: Option<f64>,
    pub year: Option<String>,
}

const ISSUE_MARKERS: &[&str] = &[
    "#", "vol", "vol.", "volume", "v", "v.", "tomo", "t", "t.", "no", "no.", "nº", "n°", "num", "num.", "issue", "cap", "cap.",
    "capitulo", "capítulo", "chapter", "ch", "ch.", "ep", "ep.", "episode", "episodio", "part", "parte",
];
const ONE_SHOTS: &[&str] = &["annual", "anual", "special", "especial", "one-shot", "oneshot"];

fn is_year(s: &str) -> bool {
    s.len() == 4 && s.parse::<u32>().is_ok_and(|y| (1900..=2099).contains(&y))
}

/// "12" → 12, "03a" → 3.1, "3.5" → 3.5. At most four digits, so years
/// and long numbers in titles are left alone.
fn issue_number(s: &str) -> Option<f64> {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let rest = &s[digits.len()..];
    let int_len = digits.split('.').next().unwrap_or("").len();
    if digits.is_empty() || int_len == 0 || int_len > 4 || digits.ends_with('.') {
        return None;
    }
    let n: f64 = digits.parse().ok()?;
    match rest.chars().collect::<Vec<_>>()[..] {
        [] => Some(n),
        // "03a", "03b": parts of one issue.
        [c] if c.is_ascii_lowercase() && !digits.contains('.') => Some(n + f64::from(c as u8 - b'a' + 1) / 10.0),
        _ => None,
    }
}

/// Reads a comic file name (without extension).
pub fn parse_comic_name(stem: &str) -> ComicName {
    // Scan-group tags go: "[TM][DI][por …][CRG]". A year in brackets stays.
    let mut year = None;
    let mut clean = String::with_capacity(stem.len());
    let mut depth = 0usize;
    let mut group = String::new();
    for c in stem.replace('_', " ").chars() {
        match c {
            '[' | '(' | '{' => {
                depth += 1;
                if depth == 1 {
                    group.clear();
                    continue;
                }
            }
            ']' | ')' | '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    if year.is_none() {
                        year = group.split(|c: char| !c.is_ascii_digit()).find(|w| is_year(w)).map(str::to_owned);
                    }
                    clean.push(' ');
                    continue;
                }
            }
            _ => {}
        }
        if depth == 0 {
            clean.push(c);
        } else {
            group.push(c);
        }
    }
    let title = collapse_ws(&clean);
    let title = title.trim_matches(|c: char| c == '-' || c == ',' || c.is_whitespace()).to_owned();
    let mut words: Vec<&str> = title.split_whitespace().collect();
    let mut out = ComicName { title: title.clone(), year, ..Default::default() };
    let Some(&last) = words.last() else { return out };

    // "Crossed Annual 2013": a one-shot of a year, not issue 2013.
    if is_year(last) && words.len() >= 3 && ONE_SHOTS.contains(&words[words.len() - 2].to_lowercase().as_str()) {
        out.year.get_or_insert_with(|| last.to_owned());
        out.series = series_from(&words[..words.len() - 2]);
        return out;
    }

    // The number, maybe glued to its marker: "#12", "v03", "Vol.3", "ch45".
    let lower = last.to_lowercase();
    let glued = ISSUE_MARKERS.iter().filter(|m| m.len() < lower.len()).find_map(|m| lower.strip_prefix(m).and_then(issue_number));
    // A bare year is not an issue number ("Batman 1989").
    let number = issue_number(&lower).filter(|_| !is_year(&lower)).or(glued).or_else(|| chapter_range(&lower));
    let Some(number) = number else { return out };
    words.pop();
    if words.last().is_some_and(|w| ISSUE_MARKERS.contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
    out.series = series_from(&words);
    out.number = Some(number);
    out
}

fn series_from(words: &[&str]) -> Option<String> {
    let s = words.join(" ");
    let s = s.trim_end_matches(|c: char| matches!(c, '-' | ',' | ':' | '#' | '.') || c.is_whitespace()).trim();
    (!s.is_empty() && s.chars().any(char::is_alphabetic)).then(|| s.to_owned())
}

/// The folder's name as a series: without "(authors)" and not a category.
fn series_folder(path: &Path) -> Option<String> {
    let dir = path.parent()?.file_name()?.to_str()?;
    let name = match dir.trim_end().strip_suffix(')').and_then(|d| d.rsplit_once('(')) {
        Some((before, _)) => before.trim(),
        None => dir.trim(),
    };
    let folded = fold_diacritics(&name.to_lowercase());
    (!name.is_empty() && !name.starts_with(['.', '_']) && !NOT_NAMES.contains(&folded.as_str())).then(|| name.to_owned())
}

/// Authors named in brackets at the end of a folder:
/// "Badlands (Garth Ennis y Jacen Burrows)", "Saga (by Brian K. Vaughan & Fiona Staples)".
pub fn authors_in_folder(path: &Path) -> Vec<String> {
    let Some(dir) = path.parent().and_then(|d| d.file_name()).and_then(|d| d.to_str()) else { return Vec::new() };
    let Some(inner) = dir.trim_end().strip_suffix(')').and_then(|d| d.rsplit_once('(')).map(|(_, i)| i.trim()) else {
        return Vec::new();
    };
    let inner = ["de ", "by ", "por ", "von ", "par "].iter().find_map(|p| inner.strip_prefix(p)).unwrap_or(inner);
    let mut names = vec![inner.to_owned()];
    for sep in [", ", " y ", " and ", " & ", " e ", " und ", " et "] {
        names = names.iter().flat_map(|n| n.split(sep).map(str::to_owned).collect::<Vec<_>>()).collect();
    }
    let names: Vec<String> = names.into_iter().map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).collect();
    if !names.is_empty() && names.iter().all(|n| looks_like_name(n)) { names } else { Vec::new() }
}

/// Words that may start in lower case inside a person's name.
const NAME_PARTICLES: &[&str] = &[
    "de", "del", "la", "las", "los", "y", "e", "i", "van", "von", "der", "den", "da", "di", "do", "du", "le", "dos", "das", "al", "bin",
    "ibn", "ben", "zu", "ter",
];

/// Words of folder names that sort books by kind rather than by author
/// ("Ciencia Ficción", "Historical Fiction", "Varios Autores"…).
const NOT_NAMES: &[&str] = &[
    "adult", "adults", "adventure", "adventures", "art", "arte", "author", "authors", "autor", "autores", "aventura", "aventuras",
    "biblioteca", "bibliotecas", "biografia", "biografias", "biography", "book", "books", "calibre", "children", "ciencia", "ciencias",
    "classics", "clasicos", "cocina", "coleccion", "colecciones", "collection", "collections", "comic", "comics", "cooking", "crime",
    "cuentos", "descargas", "desconocido", "documents", "downloads", "drama", "ebook", "ebooks", "economia", "economics", "ensayo",
    "ensayos", "erotica", "fantasia", "fantasy", "fiction", "ficcion", "filosofia", "general", "historia", "historias", "historical",
    "history", "horror", "humor", "infantil", "juvenil", "leidos", "libro", "libros", "library", "literatura", "literature", "magazines",
    "manga", "manuales", "misterio", "mystery", "new", "nonfiction", "novela", "novelas", "novels", "otros", "pendientes", "philosophy",
    "poesia", "poetry", "policiaca", "politica", "politics", "psicologia", "psychology", "read", "relatos", "religion", "revistas",
    "romance", "romantica", "saga", "sagas", "science", "series", "short", "stories", "teatro", "terror", "thriller", "thrillers",
    "travel", "unknown", "unread", "various", "varios", "viajes", "western", "young",
];

/// Whether `s` reads like a person's name: two to six words, no digits,
/// every word capitalised except particles such as "de" or "von", and
/// none of them a genre or category word.
pub fn looks_like_name(s: &str) -> bool {
    let words: Vec<&str> = s.split_whitespace().collect();
    if !(2..=6).contains(&words.len()) || s.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    if words.iter().any(|w| NOT_NAMES.contains(&fold_diacritics(&w.to_lowercase()).as_str())) {
        return false;
    }
    let capital = |w: &str| w.chars().next().is_some_and(char::is_uppercase);
    capital(words[0])
        && capital(words[words.len() - 1])
        && words.iter().all(|w| {
            (capital(w) || NAME_PARTICLES.contains(&w.to_lowercase().as_str()))
                && w.chars().all(|c| c.is_alphabetic() || matches!(c, '.' | '\'' | '’' | '-'))
        })
}

/// The author named by the folder a book is in, when that folder looks like
/// a person's name. Calibre's `Author/Title (12)/file` layout is understood.
pub fn author_from_folder(path: &Path) -> Option<String> {
    let mut dirs = path.ancestors().skip(1).filter_map(|d| d.file_name()?.to_str());
    let mut dir = dirs.next()?;
    let calibre = dir.strip_suffix(')').and_then(|d| d.rsplit_once(" (")).is_some_and(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if calibre {
        dir = dirs.next()?;
    }
    if dir.starts_with(['_', '.']) {
        return None;
    }
    let name = collapse_ws(&dir.replace('_', " "));
    looks_like_name(&name).then_some(name)
}

/// Fills in title/author from the file name when missing.
/// Recognises "Author - Title", "Title (Author)" and "Title-Author_Name".
pub fn fill_from_filename(m: &mut Metadata, path: &Path) {
    let raw = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let stem = collapse_ws(&raw.replace('_', " "));
    let has_title = m.title.as_deref().is_some_and(|t| !t.trim().is_empty());
    if has_title && !m.authors.is_empty() {
        return;
    }
    let (author, title) = if let Some((a, t)) = stem.split_once(" - ") {
        (Some(a.trim().to_owned()), t.trim().to_owned())
    } else if let (Some(open), true) = (stem.rfind('('), stem.ends_with(')')) {
        (Some(stem[open + 1..stem.len() - 1].trim().to_owned()), stem[..open].trim().to_owned())
    } else if let Some((t, a)) = stem.rsplit_once('-').filter(|(t, a)| raw.contains('_') && !t.trim().is_empty() && looks_like_name(a)) {
        // "Habla_el_General-Agustin_Blanco_Munoz": words joined by "_", author after the last "-".
        (Some(a.trim().to_owned()), t.trim().to_owned())
    } else {
        (None, stem.clone())
    };
    if !has_title {
        m.title = Some(if title.is_empty() { stem } else { title });
    }
    if m.authors.is_empty() {
        if let Some(a) = author.filter(|a| !a.is_empty() && !a.chars().all(|c| c.is_ascii_digit())) {
            m.authors.push(a);
        }
    }
}

/// Sort key: leading articles removed, lowercase, no diacritics.
/// Width numbers are padded to, so "5" sorts before "11".
const NUMBER_WIDTH: usize = 10;

/// Key for sorting titles: lowercase, without accents or punctuation, without
/// a leading article, and with numbers padded so they sort naturally.
pub fn sort_key(s: &str) -> String {
    let folded = fold_diacritics(&s.to_lowercase());
    // Punctuation inside a word disappears: "(des)ventajas" → "desventajas".
    let words: Vec<String> = folded
        .split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>())
        .filter(|w| !w.is_empty())
        .map(|w| pad_numbers(&w))
        .collect();
    const ARTICLES: [&str; 14] = ["the", "a", "an", "el", "la", "los", "las", "un", "una", "le", "les", "der", "die", "das"];
    // "A & C" keeps its "a": an article is followed by a real word.
    let skip = usize::from(words.len() > 1 && ARTICLES.contains(&words[0].as_str()) && words[1].chars().count() > 1);
    words[skip..].join(" ")
}

fn pad_numbers(word: &str) -> String {
    let mut out = String::with_capacity(word.len() + NUMBER_WIDTH);
    let mut digits = String::new();
    for c in word.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            let trimmed = digits.trim_start_matches('0');
            let n = if trimmed.is_empty() { "0" } else { trimmed };
            out.extend(std::iter::repeat_n('0', NUMBER_WIDTH.saturating_sub(n.len())));
            out.push_str(n);
            digits.clear();
        }
        if c != ' ' {
            out.push(c);
        }
    }
    out
}

/// "Gabriel García Márquez" → "marquez, gabriel garcia" (simple heuristic).
pub fn author_sort_key(name: &str) -> String {
    let name = fold_diacritics(&name.to_lowercase());
    if name.contains(',') {
        return name;
    }
    let parts: Vec<&str> = name.split_whitespace().collect();
    match parts.len() {
        0 | 1 => name,
        _ => format!("{}, {}", parts[parts.len() - 1], parts[..parts.len() - 1].join(" ")),
    }
}

pub fn fold_diacritics(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_keep_their_paragraphs() {
        assert_eq!(strip_html("<p>One   line.</p><p>Two <b>bold</b>.</p>"), "One line.\n\nTwo bold .");
        assert_eq!(strip_html("First.\n\n\nSecond.<br/>Third &amp; last"), "First.\n\nSecond.\n\nThird & last");
        assert_eq!(strip_html("  <div> </div> "), "");
        assert_eq!(strip_html("a < b and c"), "a");
    }

    #[test]
    fn natural_sort() {
        let mut v = vec!["p10.jpg", "p2.jpg", "P1.jpg", "p02b.jpg"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, vec!["P1.jpg", "p2.jpg", "p02b.jpg", "p10.jpg"]);
    }

    #[test]
    fn resolve_paths() {
        assert_eq!(resolve_zip_path("OEBPS/text", "../images/c%20v.jpg#x"), "OEBPS/images/c v.jpg");
        assert_eq!(resolve_zip_path("", "cover.jpg"), "cover.jpg");
    }

    #[test]
    fn comic_names() {
        let p = |s: &str| {
            let n = parse_comic_name(s);
            (n.series, n.number, n.year)
        };
        let s = |x: &str| Some(x.to_owned());
        assert_eq!(p("Crossed - Badlands 012 [TM][DI][por Agamotto y Ntellez11][CRG]"), (s("Crossed - Badlands"), Some(12.0), None));
        assert_eq!(parse_comic_name("Crossed - Badlands 012 [TM][CRG]").title, "Crossed - Badlands 012");
        assert_eq!(p("Crossed 3D 01 (Avatar 2011) [ntellez@CRG 17 Aniversario]"), (s("Crossed 3D"), Some(1.0), s("2011")));
        assert_eq!(p("Crossed 00"), (s("Crossed"), Some(0.0), None));
        assert_eq!(p("Crossed - Wish You Were Here 03b"), (s("Crossed - Wish You Were Here"), Some(3.2), None));
        assert_eq!(p("Crossed Annual 2013 [TD]"), (s("Crossed"), None, s("2013")));
        assert_eq!(p("Crossed Special 2014"), (s("Crossed"), None, s("2014")));
        assert_eq!(p("Solo Leveling v03"), (s("Solo Leveling"), Some(3.0), None));
        assert_eq!(p("Solo Leveling Vol. 3"), (s("Solo Leveling"), Some(3.0), None));
        assert_eq!(p("One Piece - Capitulo 1045"), (s("One Piece"), Some(1045.0), None));
        assert_eq!(p("Saga #54 (2018)"), (s("Saga"), Some(54.0), s("2018")));
        // A number without a series: the folder gives it.
        assert_eq!(p("Tomo_07"), (None, Some(7.0), None));
        assert_eq!(p("12"), (None, Some(12.0), None));
        // Not issue numbers.
        assert_eq!(p("1984"), (None, None, None));
        assert_eq!(p("Batman 1989"), (None, None, None));
        assert_eq!(p("Watchmen"), (None, None, None));
        assert_eq!(p("Maus [Integral]").0, None);
    }

    #[test]
    fn comic_authors_from_the_folder() {
        let a = |p: &str| authors_in_folder(Path::new(p));
        assert_eq!(a("/c/Crossed/Badlands (Garth Ennis y Jacen Burrows)/x.cbr"), ["Garth Ennis", "Jacen Burrows"]);
        assert_eq!(a("/c/Saga (by Brian K. Vaughan & Fiona Staples)/x.cbz"), ["Brian K. Vaughan", "Fiona Staples"]);
        assert!(a("/c/Crossed 3D/x.cbr").is_empty());
        assert!(a("/c/Batman (2016)/x.cbr").is_empty());
        assert!(a("/c/Crossed (de G.Ennis y J.Burrows)/x.cbr").is_empty(), "initials are not full names");

        let mut m = Metadata::default();
        fill_comic_from_path(&mut m, Path::new("/c/Badlands (Garth Ennis y Jacen Burrows)/Crossed - Badlands 001 [CRG].cbr"));
        assert_eq!((m.title.as_deref(), m.series.as_deref(), m.series_index), (Some("Crossed - Badlands 001"), Some("Crossed - Badlands"), Some(1.0)));
        assert_eq!(m.authors, ["Garth Ennis", "Jacen Burrows"], "not \"Crossed\" from the hyphen");
        let mut m = Metadata::default();
        fill_comic_from_path(&mut m, Path::new("/c/One Piece (Eiichiro Oda)/Tomo 07.cbz"));
        assert_eq!((m.series.as_deref(), m.series_index, m.authors.clone()), (Some("One Piece"), Some(7.0), vec!["Eiichiro Oda".to_owned()]));
        let mut m = Metadata::default();
        fill_comic_from_path(&mut m, Path::new("/c/Comics/07.cbz"));
        assert_eq!(m.series, None, "a category folder is not a series");
        // ComicInfo.xml wins.
        let mut m = Metadata { series: Some("Real".into()), series_index: Some(5.0), title: Some("Real #5".into()), ..Default::default() };
        fill_comic_from_path(&mut m, Path::new("/c/Other 09.cbz"));
        assert_eq!((m.title.as_deref(), m.series.as_deref(), m.series_index), (Some("Real #5"), Some("Real"), Some(5.0)));
    }

    #[test]
    fn files_with_several_chapters() {
        let parse = |p: &str| {
            let mut m = Metadata::default();
            fill_from_path(&mut m, Path::new(p));
            (m.title.unwrap_or_default(), m.authors.join("; "), m.series, m.series_index)
        };
        assert_eq!(parse("/c/Leviathan/Leviatán - 01-10.pdf"), ("Leviatán 01-10".into(), "".into(), Some("Leviatán".into()), Some(1.0)));
        assert_eq!(parse("/c/Leviathan/Leviatán - 101-110.pdf").3, Some(101.0));
        assert_eq!(parse("/b/Ana Paz - 1939-1945.epub"), ("1939-1945".into(), "Ana Paz".into(), None, None));
        assert_eq!(parse("/b/Ana Paz - 1984.epub"), ("1984".into(), "Ana Paz".into(), None, None));
        assert_eq!(parse("/b/Ana Paz - 10-2.epub").1, "Ana Paz");
        let c = parse_comic_name("Leviatán - 11-20");
        assert_eq!((c.series.as_deref(), c.number), (Some("Leviatán"), Some(11.0)));
    }

    #[test]
    fn filename_parsing() {
        let mut m = Metadata::default();
        fill_from_filename(&mut m, Path::new("/x/Isaac Asimov - Fundación.epub"));
        assert_eq!(m.title.as_deref(), Some("Fundación"));
        assert_eq!(m.authors, vec!["Isaac Asimov"]);
    }

    #[test]
    fn author_from_the_path() {
        let parse = |p: &str| {
            let mut m = Metadata::default();
            fill_from_path(&mut m, Path::new(p));
            (m.title.unwrap_or_default(), m.authors.join("; "))
        };
        assert_eq!(parse("/b/Frank_Caudett/002_contra_Andromeda.epub"), ("002 contra Andromeda".into(), "Frank Caudett".into()));
        assert_eq!(parse("/b/Marta_Rivera_de_la_Cruz/Que_veinte.epub").1, "Marta Rivera de la Cruz");
        assert_eq!(parse("/b/Jordi_Sierra_i_Fabra/Algunos_dias.epub").1, "Jordi Sierra i Fabra");
        assert_eq!(parse("/b/_Otros/Habla_el_General-Agustin_Blanco_Munoz.epub"), ("Habla el General".into(), "Agustin Blanco Munoz".into()));
        assert_eq!(parse("/b/_Otros/Heroes_de_Tarsi-A_J_Ogayas.epub").1, "A J Ogayas");
        assert_eq!(parse("/c/Ursula K. Le Guin/A Wizard of Earthsea (42)/book.epub").1, "Ursula K. Le Guin");
        // Folders and hyphens that are not names are left alone.
        assert_eq!(parse("/b/_Otros/Sin_autor.epub").1, "");
        assert_eq!(parse("/b/Science Fiction 2024/x.epub").1, "");
        assert_eq!(parse("/b/epub/x.epub").1, "");
        assert_eq!(parse("/b/Varios_autores/x.epub").1, "");
        assert_eq!(parse("/b/Ciencia_Ficción/x.epub").1, "");
        assert_eq!(parse("/b/Historical Fiction/x.epub").1, "");
        assert_eq!(parse("/b/Varios Autores/x.epub").1, "");
        assert_eq!(parse("/b/Comics/The_Amazing_Spider-Man.cbz"), ("The Amazing Spider-Man".into(), "".into()));
        assert_eq!(parse("/b/Novelas/Spider-Man Returns.epub").1, "");
    }

    #[test]
    fn sorting_keys() {
        assert_eq!(sort_key("El Señor de los Anillos"), "senor de los anillos");
        // Punctuation never decides the order.
        assert_eq!(sort_key("El 'Problema Ruso' al final"), "problema ruso al final");
        assert_eq!(sort_key("Las (des)ventajas de ser virgen"), "desventajas de ser virgen");
        assert_eq!(sort_key("¡Hola!"), "hola");
        // A lone letter after "A" is not an article.
        assert_eq!(sort_key("A & C Una historia"), "a c una historia");
        // Numbers sort naturally.
        assert!(sort_key("Saga #5") < sort_key("Saga #11"));
        assert!(sort_key("Abyss 10466") < sort_key("Abyss 100313"));
        assert!(sort_key("002 contra Andromeda") < sort_key("Andromeda"));
        assert_eq!(author_sort_key("Gabriel García Márquez"), "marquez, gabriel garcia");
    }
}
