//! Everything Biblion downloads: books, audiobooks, dictionaries and voices.
//! What is asked for is kept in a list on disk, and each file is gathered next
//! to its place, so a cut connection, a slow one or closing the app by mistake
//! only means going on later from the same byte.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use biblion_core::BookId;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::free::FreeError;
use crate::online::NetError;

/// No single file comes near this.
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

// ── One file ─────────────────────────────────────────────────────────────

/// What is asked of a server.
pub struct Ask<'a> {
    pub url: &'a str,
    /// The first byte wanted.
    pub from: u64,
    /// The version of the file that the start belongs to.
    pub tag: Option<&'a str>,
    /// It cannot be asked in parts: one long answer.
    pub patient: bool,
}

pub struct Answer {
    pub body: Box<dyn Read>,
    /// Where it starts: not every server can skip the beginning.
    pub start: u64,
    pub tag: Option<String>,
    /// Bytes of the whole file, when the server says.
    pub size: Option<u64>,
}

pub type Open<'a> = &'a dyn Fn(&Ask) -> Result<Answer, NetError>;

/// A file to get.
pub struct Want<'a> {
    pub source: &'static str,
    pub url: &'a str,
    /// How it starts, to tell it from a web page.
    pub magic: &'a [u8],
    /// Its size and contents are checked later, so any start is good.
    pub checked: bool,
}

fn beside(path: &Path, end: &str) -> PathBuf {
    path.with_file_name(format!("{}{end}", path.file_name().unwrap_or_default().to_string_lossy()))
}

/// The file while it is not whole.
pub fn part(path: &Path) -> PathBuf {
    beside(path, ".part")
}

pub fn len(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |m| m.len())
}

/// Written as the version of a file that cannot be asked in parts.
const WHOLE: &str = "-";

/// Gets a file, going on from what there is. It has its name only once whole.
pub fn fetch(open: Open, want: &Want, path: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
    if path.is_file() {
        progress(len(path));
        return Ok(());
    }
    let (part, tag_file) = (part(path), beside(path, ".part.tag"));
    let drop_it = || {
        let _ = fs::remove_file(&part);
        let _ = fs::remove_file(&tag_file);
    };
    let wrong = |why: &str| FreeError::from(NetError::Invalid(want.source, why.into()));
    let mut dropped = false;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(FreeError::Cancelled);
        }
        let tag = fs::read_to_string(&tag_file).ok();
        let patient = tag.as_deref() == Some(WHOLE);
        let from = if !patient && (tag.is_some() || want.checked) { len(&part) } else { 0 };
        let version = tag.as_deref().filter(|_| from > 0);
        let answer = match open(&Ask { url: want.url, from, tag: version, patient }) {
            // It ends before: this start is not of this file.
            Err(NetError::Http(_, 416)) if from > 0 && !dropped => {
                dropped = true;
                drop_it();
                continue;
            }
            a => a?,
        };
        let again = from > 0 && answer.start != from;
        // From the start, with no word of a new version: it cannot skip.
        let cannot = (again && answer.tag.as_deref() == version) || (answer.tag.is_none() && !want.checked);
        if cannot && !patient {
            fs::write(&tag_file, WHOLE)?;
            continue;
        }
        if answer.start > 0 && again {
            return Err(wrong("a piece of the file that was not asked for"));
        }
        if let (false, Some(tag)) = (patient, &answer.tag) {
            fs::write(&tag_file, tag)?;
        }
        let mut out = if answer.start > 0 { fs::OpenOptions::new().append(true).open(&part)? } else { fs::File::create(&part)? };
        let (mut body, mut size) = (answer.body, answer.start);
        let mut buf = vec![0; 64 * 1024];
        let cut = loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(FreeError::Cancelled);
            }
            let n = match body.read(&mut buf) {
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => break Some(e.to_string()),
            };
            if size == 0 && n > 0 && (!buf[..n].starts_with(want.magic) || (buf[0] == b'<' && !want.checked)) {
                drop(out);
                drop_it();
                return Err(wrong("this is not the file"));
            }
            if n == 0 {
                break answer.size.filter(|all| size < *all).map(|_| "the connection was cut".into());
            }
            size += n as u64;
            if size > answer.size.unwrap_or(MAX_FILE_BYTES).min(MAX_FILE_BYTES) {
                drop(out);
                drop_it();
                return Err(wrong("the file is too large"));
            }
            out.write_all(&buf[..n])?;
            progress(size);
        };
        match cut {
            // Something came: ask for the rest right away.
            Some(_) if size > answer.start && !patient => continue,
            Some(why) => return Err(NetError::Offline(want.source, why).into()),
            None if size == 0 => return Err(wrong("this is not the file")),
            None => {}
        }
        out.sync_all()?;
        drop(out);
        fs::rename(&part, path)?;
        let _ = fs::remove_file(&tag_file);
        return Ok(());
    }
}

// ── The list ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Gutenberg,
    Librivox,
    Dictionary,
    Voice,
    Catalog,
    /// The manga engine.
    Suwayomi,
    /// A manga chapter, by the engine's id; counted in pages.
    Manga,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Queued,
    Running,
    /// The connection failed; it tries again on its own.
    Waiting,
    Paused,
    Failed,
    Done,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub title: String,
    pub done: u64,
    /// Bytes in all, 0 when unknown.
    pub total: u64,
    pub state: State,
    pub error: Option<String>,
    /// The book that came of it.
    pub book: Option<BookId>,
    /// The folder where it is being gathered, deleted if it is cancelled.
    pub temp: Option<PathBuf>,
}

impl Item {
    fn is(&self, kind: Kind, id: &str) -> bool {
        self.kind == kind && self.id == id
    }
}

/// Why one stopped.
#[derive(Debug)]
pub enum Stop {
    Cancelled,
    /// The connection: worth trying again for as long as it takes.
    Cut(String),
    /// What came was wrong: worth trying a few times.
    Wrong(String),
    /// The user turned its source off.
    NotAllowed,
    Failed(String),
}

impl From<FreeError> for Stop {
    fn from(e: FreeError) -> Self {
        match e {
            FreeError::Cancelled => Stop::Cancelled,
            FreeError::Net(e @ (NetError::Offline(..) | NetError::Http(_, 408 | 429 | 500..=599))) => Stop::Cut(e.to_string()),
            FreeError::Net(e @ NetError::Invalid(..)) => Stop::Wrong(e.to_string()),
            FreeError::Net(e) => Stop::Failed(e.to_string()),
            FreeError::Io(e) => Stop::Failed(e.to_string()),
        }
    }
}

/// How the one at work tells what it does.
pub struct Work<'a> {
    pub cancel: &'a AtomicBool,
    pub progress: &'a dyn Fn(u64),
    /// The folder it gathers in, and the bytes in all once they are known.
    pub plan: &'a dyn Fn(PathBuf, u64),
}

type Run = dyn Fn(&Item, &Work) -> Result<Option<BookId>, Stop> + Send + Sync;

#[derive(Default)]
struct List {
    items: Vec<Item>,
    /// At work now, with the way to stop each one.
    running: Vec<(Kind, String, Arc<AtomicBool>)>,
    /// When a waiting one tries again, and how many times it has.
    tries: HashMap<(u8, String), (Instant, u32)>,
    screen: Option<Channel<Vec<Item>>>,
    shown: Option<Instant>,
    saved: Option<Instant>,
}

pub struct Downloads {
    path: PathBuf,
    list: Mutex<List>,
    wake: Condvar,
}

/// Two at a time, and never two from the same place.
const AT_ONCE: usize = 2;
const SHOW_EVERY: Duration = Duration::from_millis(200);
const SAVE_EVERY: Duration = Duration::from_secs(3);
const MAX_WAIT: Duration = Duration::from_secs(60);
const WRONG_TRIES: u32 = 3;

impl Downloads {
    /// Reads the list left by the last time. What was under way goes on.
    pub fn load(path: PathBuf) -> Self {
        let mut items: Vec<Item> = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        items.retain(|i| i.state != State::Done);
        for i in &mut items {
            if matches!(i.state, State::Running | State::Waiting) {
                i.state = State::Queued;
                i.error = None;
            }
        }
        Self { path, list: Mutex::new(List { items, ..Default::default() }), wake: Condvar::new() }
    }

    pub fn start(self: &Arc<Self>, run: Arc<Run>) {
        for _ in 0..AT_ONCE {
            let (me, run) = (self.clone(), run.clone());
            std::thread::spawn(move || loop {
                me.next(&*run);
            });
        }
    }

    pub fn watch(&self, screen: Channel<Vec<Item>>) {
        let mut list = self.list.lock().unwrap();
        list.screen = Some(screen);
        self.show(&mut list);
    }

    pub fn add(&self, kind: Kind, id: String, title: String, total: u64) {
        let mut list = self.list.lock().unwrap();
        match list.items.iter_mut().find(|i| i.is(kind, &id)) {
            Some(i) if i.state == State::Done => (i.state, i.done, i.error) = (State::Queued, 0, None),
            Some(i) if matches!(i.state, State::Paused | State::Failed | State::Waiting) => (i.state, i.error) = (State::Queued, None),
            Some(_) => {}
            None => list.items.push(Item { kind, id: id.clone(), title, done: 0, total, state: State::Queued, error: None, book: None, temp: None }),
        }
        list.tries.remove(&(kind as u8, id));
        self.changed(&mut list);
    }

    pub fn pause(&self, kind: Kind, id: &str) {
        self.pause_if(|i| i.is(kind, id));
    }

    /// Its source was turned off.
    pub fn pause_kind(&self, kind: Kind) {
        self.pause_if(|i| i.kind == kind);
    }

    fn pause_if(&self, which: impl Fn(&Item) -> bool) {
        let mut list = self.list.lock().unwrap();
        let List { items, running, .. } = &mut *list;
        for i in items.iter_mut().filter(|i| which(i) && matches!(i.state, State::Queued | State::Running | State::Waiting)) {
            (i.state, i.error) = (State::Paused, None);
            for r in running.iter().filter(|r| i.is(r.0, &r.1)) {
                r.2.store(true, Ordering::Relaxed);
            }
        }
        self.changed(&mut list);
    }

    pub fn resume(&self, kind: Kind, id: &str) {
        let mut list = self.list.lock().unwrap();
        if let Some(i) = list.items.iter_mut().find(|i| i.is(kind, id) && matches!(i.state, State::Paused | State::Failed | State::Waiting)) {
            (i.state, i.error) = (State::Queued, None);
        }
        list.tries.remove(&(kind as u8, id.into()));
        self.changed(&mut list);
    }

    /// Takes it off the list, and deletes what came if it was not whole.
    pub fn remove(&self, kind: Kind, id: &str) {
        let mut list = self.list.lock().unwrap();
        let Some(at) = list.items.iter().position(|i| i.is(kind, id)) else { return };
        let item = list.items.remove(at);
        match list.running.iter().find(|r| item.is(r.0, &r.1)) {
            // The one at work cleans when it stops.
            Some(r) => r.2.store(true, Ordering::Relaxed),
            None => clean(&item),
        }
        self.changed(&mut list);
    }

    /// Forgets the finished ones.
    pub fn clear(&self) {
        let mut list = self.list.lock().unwrap();
        list.items.retain(|i| i.state != State::Done);
        self.changed(&mut list);
    }

    /// It is on the list and not finished.
    pub fn pending(&self, kind: Kind, id: &str) -> bool {
        self.list.lock().unwrap().items.iter().any(|i| i.kind == kind && i.id == id && i.state != State::Done)
    }

    /// What was downloaded is not there any more.
    pub fn forget(&self, kind: Kind, id: &str) {
        let mut list = self.list.lock().unwrap();
        list.items.retain(|i| i.kind != kind || i.id != id || i.state != State::Done);
        self.changed(&mut list);
    }

    fn changed(&self, list: &mut MutexGuard<List>) {
        self.save(list);
        self.show(list);
        self.wake.notify_all();
    }

    fn save(&self, list: &mut MutexGuard<List>) {
        list.saved = Some(Instant::now());
        let tmp = beside(&self.path, ".new");
        let saved = serde_json::to_vec_pretty(&list.items).map_err(io::Error::other).and_then(|b| fs::write(&tmp, b)).and_then(|()| fs::rename(&tmp, &self.path));
        if let Err(e) = saved {
            tracing::warn!("the list of downloads was not saved: {e}");
        }
    }

    fn show(&self, list: &mut MutexGuard<List>) {
        list.shown = Some(Instant::now());
        if let Some(screen) = &list.screen {
            let _ = screen.send(list.items.clone());
        }
    }

    /// Waits for something to do, and does it.
    fn next(&self, run: &Run) {
        let cancel = Arc::new(AtomicBool::new(false));
        let item = {
            let mut list = self.list.lock().unwrap();
            loop {
                let now = Instant::now();
                let due = |list: &List, i: &Item| list.tries.get(&(i.kind as u8, i.id.clone())).map_or(now, |t| t.0);
                let ready = list.items.iter().position(|i| {
                    let turn = i.state == State::Queued || (i.state == State::Waiting && due(&list, i) <= now);
                    turn && !list.running.iter().any(|r| r.0 == i.kind)
                });
                if let Some(at) = ready {
                    list.items[at].state = State::Running;
                    let item = list.items[at].clone();
                    list.running.push((item.kind, item.id.clone(), cancel.clone()));
                    self.changed(&mut list);
                    break item;
                }
                let wait = list.items.iter().filter(|i| i.state == State::Waiting).map(|i| due(&list, i).saturating_duration_since(now)).min();
                let wait = wait.unwrap_or(Duration::from_secs(3600)).max(Duration::from_millis(50));
                list = self.wake.wait_timeout(list, wait).unwrap().0;
            }
        };

        let edit = |f: &dyn Fn(&mut Item)| {
            let mut list = self.list.lock().unwrap();
            if let Some(i) = list.items.iter_mut().find(|i| i.is(item.kind, &item.id)) {
                f(i);
            }
            list
        };
        let temp = Mutex::new(item.temp.clone());
        let work = Work {
            cancel: &cancel,
            progress: &|done| {
                let mut list = edit(&|i| i.done = done);
                if list.shown.is_none_or(|t| t.elapsed() >= SHOW_EVERY) {
                    self.show(&mut list);
                }
                if list.saved.is_none_or(|t| t.elapsed() >= SAVE_EVERY) {
                    self.save(&mut list);
                }
            },
            plan: &|dir, total| {
                *temp.lock().unwrap() = Some(dir.clone());
                let mut list = edit(&|i| {
                    i.temp = Some(dir.clone());
                    if total > 0 {
                        i.total = total;
                    }
                });
                self.changed(&mut list);
            },
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&item, &work))).unwrap_or_else(|_| Err(Stop::Failed("the download stopped by itself".into())));

        let mut list = self.list.lock().unwrap();
        list.running.retain(|r| !Arc::ptr_eq(&r.2, &cancel));
        let key = (item.kind as u8, item.id.clone());
        let tries = list.tries.get(&key).map_or(0, |t| t.1);
        let Some(i) = list.items.iter_mut().find(|i| i.is(item.kind, &item.id)) else {
            if result.is_err() {
                clean(&Item { temp: temp.into_inner().unwrap(), ..item });
            }
            return self.changed(&mut list);
        };
        match result {
            Ok(book) => {
                (i.state, i.error, i.book, i.temp) = (State::Done, None, book, None);
                i.total = i.total.max(i.done);
                i.done = i.total;
                list.tries.remove(&key);
            }
            // Paused, or paused and resumed: what the user said stays.
            Err(_) if i.state != State::Running => {}
            Err(Stop::Cancelled | Stop::NotAllowed) => i.state = State::Paused,
            Err(Stop::Failed(why)) => (i.state, i.error) = (State::Failed, Some(why)),
            Err(Stop::Wrong(why)) if tries + 1 >= WRONG_TRIES => (i.state, i.error) = (State::Failed, Some(why)),
            Err(Stop::Wrong(why) | Stop::Cut(why)) => {
                // Something came this time: the count starts again.
                let n = if i.done > item.done { 0 } else { tries };
                (i.state, i.error) = (State::Waiting, Some(why));
                list.tries.insert(key, (Instant::now() + Duration::from_secs(3 << n.min(5)).min(MAX_WAIT), n + 1));
            }
        }
        self.changed(&mut list);
    }
}

/// Deletes what a cancelled one had gathered: only the folders made for it.
fn clean(item: &Item) {
    let Some(dir) = &item.temp else { return };
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let ours = match item.kind {
        Kind::Gutenberg | Kind::Librivox | Kind::Catalog => name.starts_with('.') && name.ends_with(".part"),
        Kind::Dictionary => dir.parent().is_some_and(|p| p.ends_with(".download")),
        Kind::Voice => dir.parent().is_some_and(|p| p.ends_with("voices")),
        Kind::Suwayomi => dir.ends_with("suwayomi/download"),
        Kind::Manga => dir.parent().is_some_and(|p| p.ends_with("manga-pages")),
    };
    if ours && item.state != State::Done {
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A server that gives `cut` bytes in each answer.
    pub fn server<'a>(body: &'static [u8], cut: usize, tag: Option<&'static str>, log: &'a RefCell<Vec<u64>>) -> impl Fn(&Ask) -> Result<Answer, NetError> + 'a {
        move |ask| {
            log.borrow_mut().push(ask.from);
            let start = if ask.tag.is_none_or(|t| Some(t) == tag) { ask.from as usize } else { 0 };
            let end = if ask.patient { body.len() } else { (start + cut).min(body.len()) };
            Ok(Answer { body: Box::new(&body[start..end]), start: start as u64, tag: tag.map(Into::into), size: Some(body.len() as u64) })
        }
    }

    const BOOK: &[u8] = b"PK a whole book";
    fn want(checked: bool) -> Want<'static> {
        Want { source: "test", url: "x", magic: b"PK", checked }
    }

    #[test]
    fn a_file_goes_on_from_where_it_was() {
        let (tmp, log, go) = (tempfile::tempdir().unwrap(), RefCell::default(), AtomicBool::new(false));
        let path = tmp.path().join("book");
        fs::write(part(&path), &BOOK[..5]).unwrap();
        fs::write(beside(&path, ".part.tag"), "v1").unwrap();
        // Cut again and again, and still whole in the end.
        fetch(&server(BOOK, 4, Some("v1"), &log), &want(false), &path, &go, &|_| {}).unwrap();
        assert_eq!((fs::read(&path).unwrap(), log.take()), (BOOK.to_vec(), vec![5, 9, 13]));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    #[test]
    fn pieces_of_two_versions_are_never_mixed() {
        let (tmp, log, go) = (tempfile::tempdir().unwrap(), RefCell::default(), AtomicBool::new(false));
        let path = tmp.path().join("book");
        fs::write(part(&path), "PK old").unwrap();
        fs::write(beside(&path, ".part.tag"), "v0").unwrap();
        fetch(&server(BOOK, 99, Some("v1"), &log), &want(false), &path, &go, &|_| {}).unwrap();
        assert_eq!(fs::read(&path).unwrap(), BOOK);

        // With no version to compare, it is asked in one go from the start.
        let path = tmp.path().join("other");
        fs::write(part(&path), "PK old").unwrap();
        log.take();
        fetch(&server(BOOK, 4, None, &log), &want(false), &path, &go, &|_| {}).unwrap();
        assert_eq!((fs::read(&path).unwrap(), log.take()), (BOOK.to_vec(), vec![0, 0]));
    }

    #[test]
    fn a_server_that_cannot_skip_is_given_time() {
        let (tmp, go) = (tempfile::tempdir().unwrap(), AtomicBool::new(false));
        let path = tmp.path().join("book");
        let open = |a: &Ask| Ok(Answer { body: Box::new(&BOOK[..if a.patient { BOOK.len() } else { 6 }]), start: 0, tag: Some("v1".into()), size: Some(BOOK.len() as u64) });
        fetch(&open, &want(false), &path, &go, &|_| {}).unwrap();
        assert_eq!(fs::read(&path).unwrap(), BOOK);
    }

    #[test]
    fn stopping_keeps_what_came_and_a_web_page_does_not_stay() {
        let (tmp, go) = (tempfile::tempdir().unwrap(), AtomicBool::new(false));
        let path = tmp.path().join("book");
        let log = RefCell::default();
        let r = fetch(&server(BOOK, 4, Some("v1"), &log), &want(false), &path, &go, &|n| go.store(n >= 8, Ordering::Relaxed));
        assert!(matches!(r, Err(FreeError::Cancelled)) && len(&part(&path)) == 8);

        let path = tmp.path().join("page");
        let r = fetch(&server(b"<html>", 99, Some("v1"), &log), &want(false), &path, &AtomicBool::new(false), &|_| {});
        assert!(matches!(r, Err(FreeError::Net(NetError::Invalid(..)))) && !part(&path).exists());
    }

    fn until(d: &Downloads, ok: impl Fn(&[Item]) -> bool) -> Vec<Item> {
        for _ in 0..200 {
            let items = d.list.lock().unwrap().items.clone();
            if ok(&items) {
                return items;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("{:?}", d.list.lock().unwrap().items);
    }

    #[test]
    fn the_list_survives_closing_the_app() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("downloads.json");
        let d = Downloads::load(path.clone());
        d.add(Kind::Gutenberg, "1".into(), "One".into(), 10);
        d.add(Kind::Librivox, "2".into(), "Two".into(), 10);
        d.pause(Kind::Librivox, "2");
        d.list.lock().unwrap().items[0].state = State::Running;
        self::Downloads::changed(&d, &mut d.list.lock().unwrap());
        let items = Downloads::load(path.clone()).list.into_inner().unwrap().items;
        assert_eq!(items.iter().map(|i| i.state).collect::<Vec<_>>(), [State::Queued, State::Paused]);
        // A damaged list does not stop the app.
        fs::write(&path, "{").unwrap();
        assert!(Downloads::load(path).list.into_inner().unwrap().items.is_empty());
    }

    #[test]
    fn it_tries_again_pauses_and_cleans() {
        let tmp = tempfile::tempdir().unwrap();
        let d = Arc::new(Downloads::load(tmp.path().join("downloads.json")));
        let (dir, tries) = (tmp.path().join(".book.part"), Mutex::new(0));
        let gather = dir.clone();
        d.start(Arc::new(move |i, w| {
            fs::create_dir_all(&gather).unwrap();
            (w.plan)(gather.clone(), 10);
            (w.progress)(4);
            if i.id == "slow" {
                while !w.cancel.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                return Err(Stop::Cancelled);
            }
            let mut n = tries.lock().unwrap();
            *n += 1;
            if *n == 1 { Err(Stop::Cut("no network".into())) } else { Ok(Some(7)) }
        }));
        d.add(Kind::Gutenberg, "cut".into(), "Cut".into(), 0);
        let items = until(&d, |i| i[0].state == State::Waiting);
        assert_eq!((items[0].total, items[0].error.as_deref()), (10, Some("no network")));
        d.resume(Kind::Gutenberg, "cut"); // without waiting for its turn
        let items = until(&d, |i| i[0].state == State::Done);
        assert_eq!((items[0].done, items[0].book), (10, Some(7)));

        d.add(Kind::Gutenberg, "slow".into(), "Slow".into(), 0);
        until(&d, |i| i[1].done == 4);
        d.pause(Kind::Gutenberg, "slow");
        until(&d, |i| i[1].state == State::Paused);
        assert!(dir.exists());
        d.resume(Kind::Gutenberg, "slow");
        until(&d, |i| i[1].state == State::Running && i[1].done == 4);
        d.remove(Kind::Gutenberg, "slow");
        for _ in 0..100 {
            if !dir.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!dir.exists());
        d.clear();
        assert!(d.list.lock().unwrap().items.is_empty());
    }
}
