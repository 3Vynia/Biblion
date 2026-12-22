//! Book details from online sources, searched all at once: Open Library for
//! books, AniList for manga, manhwa, manhua and light novels, and the Grand
//! Comics Database for comics, which has a permission of its own. Used only when
//! the user turns it on and asks for one book; what each source answers is
//! turned into the same `Candidate`, so the UI shows one list.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ureq::config::RedirectAuthHeaders;

use crate::downloads::{Answer, Ask};
use crate::{anilist, gcd, openlibrary};

/// Sources identify clients; no personal details are sent.
pub const USER_AGENT: &str = concat!("Biblion/", env!("CARGO_PKG_VERSION"), " (local library manager)");
pub const MAX_JSON_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_COVER_BYTES: u64 = 12 * 1024 * 1024;

/// One match from any source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    /// "openlibrary", "anilist" or "gcd".
    pub source: String,
    /// The source's own id ("/works/OL45804W", "105398").
    pub key: String,
    /// What it is, when the source says: "Manga", "Manhwa", "Light novel"…
    pub kind: Option<String>,
    pub title: String,
    pub subtitle: Option<String>,
    /// Other names: romaji, native script, English.
    pub alt_titles: Vec<String>,
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub publishers: Vec<String>,
    pub isbn: Option<String>,
    /// Opaque token for `Sources::cover` ("ol:123" or an image URL).
    pub cover: Option<String>,
    /// ISO 639-1 codes when known ("en").
    pub languages: Vec<String>,
    pub pages: Option<u32>,
    pub editions: u32,
    pub volumes: Option<u32>,
    /// For a series of comics, whose issues are asked for one by one.
    pub issues: Option<u32>,
    pub subjects: Vec<String>,
    /// When the search already brings it (AniList); else see `details`.
    pub description: Option<String>,
    /// The book's page on the source, to open in a browser.
    pub url: Option<String>,
}

/// What only a second request brings: the long description and subjects.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Details {
    pub description: Option<String>,
    pub subjects: Vec<String>,
    /// For one issue of a comic: its own story, people and date.
    pub subtitle: Option<String>,
    pub authors: Vec<String>,
    pub published: Option<String>,
}

/// One source's answer: its matches, or why it had none.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceResults {
    pub source: String,
    pub label: String,
    pub candidates: Vec<Candidate>,
    pub error: Option<String>,
}

#[derive(Debug)]
pub enum NetError {
    Offline(&'static str, String),
    Http(&'static str, u16),
    Invalid(&'static str, String),
}

impl NetError {
    pub fn not_found(&self) -> bool {
        matches!(self, NetError::Http(_, 404))
    }
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetError::Offline(s, e) => write!(f, "Could not reach {s}: {e}"),
            NetError::Http(s, 404) => write!(f, "{s} has nothing for this book"),
            NetError::Http(s @ gcd::NAME, 429) => write!(f, "{s} answers only 30 searches an hour. Try again later."),
            NetError::Http(s, 429) => write!(f, "{s} asks to slow down. Try again in a minute."),
            NetError::Http(s, 401 | 403) => write!(f, "{s} did not accept the user or password"),
            NetError::Http(s, code) => write!(f, "{s} answered with an error ({code})"),
            NetError::Invalid(s, e) => write!(f, "{s} sent something unexpected: {e}"),
        }
    }
}

/// A polite HTTP client for one source: a gap between requests, timeouts and
/// size limits.
pub struct Http {
    name: &'static str,
    agent: ureq::Agent,
    gap: Duration,
    last: Mutex<Option<Instant>>,
}

impl Http {
    pub fn new(name: &'static str, gap: Duration) -> Self {
        Self::named(USER_AGENT, name, gap)
    }

    /// For a source with its own rules on how clients introduce themselves.
    pub fn named(user_agent: &str, name: &'static str, gap: Duration) -> Self {
        let agent = ureq::Agent::config_builder().user_agent(user_agent).timeout_global(Some(Duration::from_secs(20))).build().into();
        Self { name, agent, gap, last: Mutex::new(None) }
    }

    fn pace(&self) {
        let mut last = self.last.lock().unwrap();
        if let Some(t) = *last {
            if t.elapsed() < self.gap {
                std::thread::sleep(self.gap - t.elapsed());
            }
        }
        *last = Some(Instant::now());
    }

    fn fail(&self, e: ureq::Error) -> NetError {
        match e {
            ureq::Error::StatusCode(code) => NetError::Http(self.name, code),
            e => NetError::Offline(self.name, e.to_string()),
        }
    }

    pub fn get(&self, url: &str, query: &[(&str, &str)], limit: u64) -> Result<Vec<u8>, NetError> {
        self.ask(url, query, "*/*", limit)
    }

    fn ask(&self, url: &str, query: &[(&str, &str)], accept: &str, limit: u64) -> Result<Vec<u8>, NetError> {
        self.ask_as(url, query, accept, limit, None)
    }

    /// With the user's own login, for a server of theirs.
    pub fn ask_as(&self, url: &str, query: &[(&str, &str)], accept: &str, limit: u64, login: Option<&str>) -> Result<Vec<u8>, NetError> {
        self.pace();
        let mut req = self.agent.get(url).header("Accept", accept);
        if let Some(login) = login {
            req = req.header("Authorization", login);
        }
        for (k, v) in query {
            req = req.query(*k, *v);
        }
        let mut res = req.config().redirect_auth_headers(RedirectAuthHeaders::SameHost).build().call().map_err(|e| self.fail(e))?;
        res.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| NetError::Offline(self.name, e.to_string()))
    }

    pub fn get_json(&self, url: &str, query: &[(&str, &str)]) -> Result<Value, NetError> {
        let bytes = self.ask(url, query, "application/json", MAX_JSON_BYTES)?;
        serde_json::from_slice(&bytes).map_err(|e| NetError::Invalid(self.name, e.to_string()))
    }

    /// Opens a file to download, to be read as it comes. A server that answers
    /// in parts is asked again often, so that a connection that went silent is
    /// noticed; one that cannot gets all the time it needs.
    pub fn open(&self, ask: &Ask) -> Result<Answer, NetError> {
        self.open_as(ask, None, true)
    }

    /// `secure`: only over https. A login is only sent on within the same server.
    pub fn open_as(&self, ask: &Ask, login: Option<&str>, secure: bool) -> Result<Answer, NetError> {
        self.pace();
        // As it is kept: sizes and positions mean nothing if it is compressed.
        let mut req = self.agent.get(ask.url).header("Accept-Encoding", "identity");
        if let Some(login) = login {
            req = req.header("Authorization", login);
        }
        if ask.from > 0 {
            req = req.header("Range", format!("bytes={}-", ask.from));
            if let Some(tag) = ask.tag {
                req = req.header("If-Range", tag);
            }
        }
        let res = req
            .config()
            .https_only(secure)
            .redirect_auth_headers(RedirectAuthHeaders::SameHost)
            .timeout_global(None)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_recv_body(Some(Duration::from_secs(if ask.patient { 12 * 3600 } else { 60 })))
            .build()
            .call()
            .map_err(|e| self.fail(e))?;
        let header = |name: &str| res.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_owned);
        // "bytes 500-999/1000"
        let range = header("content-range").filter(|_| res.status() == 206).and_then(|r| {
            let (span, all) = r.strip_prefix("bytes ")?.split_once('/')?;
            Some((span.split_once('-')?.0.parse().ok()?, all.parse().ok()))
        });
        if res.status() == 206 && range.is_none() {
            return Err(NetError::Invalid(self.name, "a piece of a file without its place".into()));
        }
        let (start, size) = range.unwrap_or_else(|| (0, header("content-length").and_then(|n| n.parse().ok())));
        let tag = header("etag").filter(|t| !t.starts_with("W/")).or_else(|| header("last-modified"));
        Ok(Answer { body: Box::new(res.into_body().into_reader()), start, tag, size })
    }

    pub fn post_json(&self, url: &str, body: &Value) -> Result<Value, NetError> {
        self.pace();
        let mut res = self
            .agent
            .post(url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send(body.to_string())
            .map_err(|e| self.fail(e))?;
        let bytes = res.body_mut().with_config().limit(MAX_JSON_BYTES).read_to_vec().map_err(|e| NetError::Offline(self.name, e.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|e| NetError::Invalid(self.name, e.to_string()))
    }
}

pub struct Sources {
    pub openlibrary: openlibrary::Client,
    pub anilist: anilist::Client,
    pub gcd: gcd::Client,
}

impl Default for Sources {
    fn default() -> Self {
        Self { openlibrary: openlibrary::Client::new(), anilist: anilist::Client::new(), gcd: gcd::Client::new() }
    }
}

impl Sources {
    /// Asks every source at once. A source that fails does not hide the others.
    pub fn search(&self, title: &str, author: &str, isbn: &str, comics: bool) -> Vec<SourceResults> {
        let wrap = |source: &str, label: &str, r: Result<Vec<Candidate>, NetError>| match r {
            Ok(candidates) => SourceResults { source: source.into(), label: label.into(), candidates, error: None },
            Err(e) => SourceResults { source: source.into(), label: label.into(), candidates: Vec::new(), error: Some(e.to_string()) },
        };
        std::thread::scope(|s| {
            let ol = s.spawn(|| self.openlibrary.search(title, author, isbn));
            let al = s.spawn(|| self.anilist.search(title, author));
            let gcd = comics.then(|| s.spawn(|| self.gcd.search(title)));
            let join = |h: std::thread::ScopedJoinHandle<'_, Result<Vec<Candidate>, NetError>>, name: &'static str| {
                h.join().unwrap_or_else(|_| Err(NetError::Invalid(name, "the search stopped".into())))
            };
            let mut all = vec![wrap("openlibrary", "Open Library", join(ol, "Open Library")), wrap("anilist", "AniList", join(al, "AniList"))];
            if let Some(h) = gcd {
                all.push(wrap("gcd", gcd::NAME, join(h, gcd::NAME)));
            }
            all
        })
    }

    /// The description and subjects, when the search did not bring them.
    /// `number` says which issue of a comic series.
    pub fn details(&self, source: &str, key: &str, number: Option<&str>) -> Result<Details, NetError> {
        match source {
            "openlibrary" => self.openlibrary.work(key),
            // AniList answers everything in the search.
            "anilist" => Ok(Details::default()),
            "gcd" => self.gcd.issue(key, number),
            other => Err(NetError::Invalid("Biblion", format!("unknown source {other}"))),
        }
    }

    /// A cover image from a candidate's token. Only the sources' own image
    /// servers are ever contacted.
    pub fn cover(&self, token: &str, large: bool) -> Result<Vec<u8>, NetError> {
        if let Some(id) = token.strip_prefix("ol:") {
            let id = id.parse().map_err(|_| NetError::Invalid("Open Library", format!("not a cover id: {id}")))?;
            return self.openlibrary.cover(id, large);
        }
        if anilist::valid_cover_url(token) {
            return self.anilist.cover(token);
        }
        Err(NetError::Invalid("Biblion", "not a cover from a known source".into()))
    }
}

pub fn strings(v: &Value, take: usize) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).take(take).map(str::to_owned).collect())
        .unwrap_or_default()
}

pub fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}
