//! Grand Comics Database (comics.org): comics from everywhere, issue by
//! issue. See `online` for how sources are used; this one has its own
//! permission and is asked only about comics.
//!
//! Its data is licensed CC BY-SA 4.0 and is always shown with its source and
//! a link. Covers belong to their publishers, so they are not fetched.
//! Without an account it answers 30 requests an hour, so answers are kept
//! while Biblion is open and nothing is asked twice.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use crate::online::{text, Candidate, Details, Http, NetError};

const API: &str = "https://www.comics.org/api/v2";
pub const NAME: &str = "Grand Comics Database";
const MAX_RESULTS: usize = 20;

pub struct Client {
    http: Http,
    answers: Mutex<HashMap<String, Arc<Value>>>,
}

impl Client {
    pub fn new() -> Self {
        Self { http: Http::new(NAME, Duration::from_secs(1)), answers: Mutex::default() }
    }

    fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Arc<Value>, NetError> {
        let key = format!("{path}{query:?}");
        if let Some(v) = self.answers.lock().unwrap().get(&key) {
            return Ok(v.clone());
        }
        let v = Arc::new(self.http.get_json(&format!("{API}{path}"), query)?);
        self.answers.lock().unwrap().insert(key, v.clone());
        Ok(v)
    }

    /// Series by name. Punctuation differs between catalogues ("Crossed -
    /// Badlands", "Crossed: Badlands"), so it is tried without it, and then
    /// with what comes before it.
    pub fn search(&self, title: &str) -> Result<Vec<Candidate>, NetError> {
        for name in names(title) {
            let v = self.get("/series/", &[("search", &name), ("page_size", "50")])?;
            let found = parse_series(&v, title);
            if !found.is_empty() {
                return Ok(found);
            }
        }
        Ok(Vec::new())
    }

    /// One issue of a series. Empty when the series has no such issue.
    pub fn issue(&self, series: &str, number: Option<&str>) -> Result<Details, NetError> {
        let bad = |what: &str| NetError::Invalid(NAME, format!("not a {what} id: {series}"));
        let series: u64 = series.parse().map_err(|_| bad("series"))?;
        let series = series.to_string();
        // Variant covers are issues of their own there; the originals will do.
        let all = [("series", series.as_str()), ("variant_of", "false"), ("page_size", "100")];
        let first = self.get("/issues/", &all)?;
        let mut id = find_issue(&first, number);
        if let (None, Some(n), true) = (id, number, first["next"].is_string()) {
            let page = self.get("/issues/", &[all[0], all[1], ("number", n)])?;
            id = find_issue(&page, number);
        }
        let Some(id) = id else { return Ok(Details::default()) };
        Ok(parse_issue(&*self.get(&format!("/issues/{id}/"), &[])?))
    }
}

fn names(title: &str) -> Vec<String> {
    const DASHES: [&str; 3] = ["-", "–", "—"];
    // "Spider-Man" keeps its hyphen: only loose dashes and colons go.
    let parts: Vec<&str> = title.split_whitespace().collect();
    let whole: Vec<&str> = parts.iter().filter(|w| !DASHES.contains(w)).map(|w| w.trim_end_matches([':', ','])).filter(|w| !w.is_empty()).collect();
    let mut head = Vec::new();
    for w in &parts {
        if DASHES.contains(w) {
            break;
        }
        head.push(w.trim_end_matches(':'));
        if w.ends_with(':') {
            break;
        }
    }
    let mut out = vec![whole.join(" "), head.join(" ")];
    out.dedup();
    out.retain(|n| !n.is_empty());
    out
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// The closest names first; the database's own order breaks ties.
fn parse_series(v: &Value, title: &str) -> Vec<Candidate> {
    let wanted = words(title);
    let mut found: Vec<(usize, Candidate)> = v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let id = s["id"].as_u64()?;
            let title = text(&s["name"])?;
            let has = words(&title);
            let shared = wanted.iter().filter(|w| has.contains(w)).count();
            let apart = wanted.len() + has.len() - (2 * shared).min(wanted.len() + has.len());
            Some((
                apart,
                Candidate {
                    source: "gcd".into(),
                    key: id.to_string(),
                    kind: Some("Comic".into()),
                    title,
                    subtitle: None,
                    alt_titles: Vec::new(),
                    authors: Vec::new(),
                    year: s["year_began"].as_i64().and_then(|y| i32::try_from(y).ok()),
                    publishers: text(&s["publisher"]["name"]).into_iter().collect(),
                    isbn: None,
                    cover: None,
                    languages: text(&s["language"]).into_iter().collect(),
                    pages: None,
                    editions: 0,
                    volumes: None,
                    issues: Some(s["issue_count"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0)),
                    subjects: Vec::new(),
                    description: None,
                    url: Some(format!("https://www.comics.org/series/{id}/")),
                },
            ))
        })
        .collect();
    found.sort_by_key(|(apart, _)| *apart);
    found.into_iter().take(MAX_RESULTS).map(|(_, c)| c).collect()
}

/// The issue with that number, or the only one there is.
fn find_issue(v: &Value, number: Option<&str>) -> Option<u64> {
    let issues = v["results"].as_array()?;
    let plain = |n: &str| n.trim().trim_start_matches('0').to_lowercase();
    let found = match number {
        Some(n) => issues.iter().find(|i| i["number"].as_str().is_some_and(|x| plain(x) == plain(n))),
        None => None,
    };
    found.or_else(|| (issues.len() == 1 && number.is_none()).then(|| &issues[0]))?["id"].as_u64()
}

fn push(list: &mut Vec<String>, name: &str, max: usize) {
    // "Garth Ennis (credited)", "Jacen Burrows [as J. Burrows]".
    let name = name.split(['(', '[']).next().unwrap_or("").trim();
    if !name.is_empty() && name != "?" && list.len() < max && !list.iter().any(|n| n == name) {
        list.push(name.to_owned());
    }
}

fn parse_issue(v: &Value) -> Details {
    let mut d = Details::default();
    let stories: Vec<&Value> = v["stories"].as_array().into_iter().flatten().filter(|s| s["type"]["name"].as_str() == Some("comic story")).collect();
    // Who wrote it, and then who drew it.
    for role in ["script", "pencils"] {
        for s in &stories {
            for name in s[role].as_array().into_iter().flatten().filter_map(Value::as_str) {
                push(&mut d.authors, name, 6);
            }
        }
    }
    // Many issues have only their cover described, with the genre at least.
    let any: Vec<&Value> = v["stories"].as_array().into_iter().flatten().collect();
    for s in if stories.is_empty() { &any } else { &stories } {
        for genre in s["genre"].as_str().unwrap_or("").split(';') {
            let mut c = genre.trim().chars();
            let genre: String = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
            push(&mut d.subjects, &genre, 8);
        }
    }
    let told: Vec<String> = stories.iter().filter_map(|s| text(&s["synopsis"])).collect();
    d.description = (!told.is_empty()).then(|| told.join("\n\n"));
    d.subtitle = text(&v["title"]).or_else(|| stories.first().and_then(|s| text(&s["title"]))).map(|t| t.trim_matches(['[', ']']).to_owned());
    // "2015-03-00" when only the month is known. The cover date, as readers
    // and other catalogues count it.
    d.published = text(&v["key_date"]).map(|k| k.trim_end_matches("-00").to_owned()).filter(|k| k.len() >= 4 && !k.starts_with("0000"));
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_are_tried_without_punctuation() {
        assert_eq!(names("Crossed - Badlands"), ["Crossed Badlands", "Crossed"]);
        assert_eq!(names("Crossed: Wish You Were Here"), ["Crossed Wish You Were Here", "Crossed"]);
        assert_eq!(names("The Amazing Spider-Man"), ["The Amazing Spider-Man"]);
        assert!(names("  ").is_empty());
    }

    #[test]
    fn the_closest_series_comes_first() {
        let v = json!({ "results": [
            { "id": 1, "name": "Crossed", "year_began": 2008, "language": "en", "publisher": { "id": 5, "name": "Avatar Press" }, "issue_count": 10 },
            { "id": 2, "name": "Crossed: Wish You Were Here", "issue_count": 4 },
            { "id": 3 }, { "name": "No id" },
        ] });
        let found = parse_series(&v, "Crossed - Wish You Were Here");
        assert_eq!(found.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["2", "1"]);
        assert_eq!((found[1].issues, found[1].publishers[0].as_str(), found[1].year), (Some(10), "Avatar Press", Some(2008)));
        assert!(parse_series(&json!({ "detail": "odd" }), "x").is_empty());
    }

    #[test]
    fn issues_are_found_by_number() {
        let v = json!({ "results": [{ "id": 10, "number": "1" }, { "id": 20, "number": "2" }] });
        assert_eq!(find_issue(&v, Some("02")), Some(20));
        assert_eq!(find_issue(&v, Some("3")), None);
        assert_eq!(find_issue(&v, None), None);
        assert_eq!(find_issue(&json!({ "results": [{ "id": 7, "number": "[nn]" }] }), None), Some(7));
    }

    #[test]
    fn an_issue_gives_its_people_date_and_genre() {
        let v = json!({ "title": "", "key_date": "2012-02-00", "stories": [
            { "type": { "name": "cover" }, "title": "", "pencils": ["Cover Artist"], "genre": "x" },
            { "type": { "name": "comic story" }, "title": "Of the World in Its Becoming", "script": ["Garth Ennis (credited)"],
              "pencils": ["Jacen Burrows", "Garth Ennis"], "genre": "horror-suspense; war", "synopsis": "" },
        ] });
        let d = parse_issue(&v);
        assert_eq!(d.authors, ["Garth Ennis", "Jacen Burrows"]);
        assert_eq!(d.subjects, ["Horror-suspense", "War"]);
        assert_eq!((d.subtitle.as_deref(), d.published.as_deref(), d.description), (Some("Of the World in Its Becoming"), Some("2012-02"), None));
        let d = parse_issue(&json!({ "stories": [{ "type": { "name": "cover" }, "pencils": ["Cover Artist"], "genre": "horror-suspense" }] }));
        assert_eq!((d.authors.len(), d.subjects), (0, vec!["Horror-suspense".to_owned()]));
        assert_eq!(parse_issue(&json!({})), Details::default());
    }

    #[test]
    #[ignore]
    fn live_issue() {
        let c = Client::new();
        let series = c.search("Crossed - Badlands").unwrap();
        assert_eq!(series[0].title, "Crossed Badlands");
        let d = c.issue(&series[0].key, Some("75")).unwrap();
        println!("{:?}\n{d:?}", series[0]);
        assert_eq!(d.authors, ["Kieron Gillen", "Rafa Lopez"]);
    }
}
