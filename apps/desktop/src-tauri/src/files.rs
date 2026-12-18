//! The library's files: copying books elsewhere, moving them between its
//! folders and giving them tidy names. Everything is planned first, so the
//! user sees it before saying yes; nothing is ever overwritten, and moves and
//! new names can be undone.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use biblion_core::{Book, BookId, Format, Library};
use serde::{Deserialize, Serialize};

use crate::free::file_name;
use crate::location::copy_all;
use crate::relocate::{free_space, same_drive, size};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    Copy,
    Move,
    Rename,
}

/// How the files are called.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Naming {
    Keep,
    TitleAuthor,
    AuthorTitle,
    SeriesTitle,
}

/// The folders made inside the chosen one.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    None,
    Author,
    AuthorSeries,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Order {
    pub task: Task,
    pub books: Vec<BookId>,
    /// Where they go; a new name leaves them where they are.
    pub folder: Option<PathBuf>,
    pub naming: Naming,
    pub layout: Layout,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub id: BookId,
    pub from: PathBuf,
    pub to: PathBuf,
}

#[derive(Debug, Default, Serialize)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub bytes: u64,
    /// Already where and how they should be.
    pub same: usize,
    /// Their file is gone.
    pub missing: usize,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub done: usize,
    /// (path, reason) of the files left as they were.
    pub failed: Vec<(String, String)>,
    pub cancelled: bool,
}

/// The file's new name, without its extension; None keeps the one it has.
fn stem(b: &Book, naming: Naming) -> Option<String> {
    let m = &b.metadata;
    let title = m.title.as_deref().map(str::trim).filter(|t| !t.is_empty())?;
    let author = m.authors.first().map(String::as_str);
    let name = match (naming, author) {
        (Naming::Keep, _) => return None,
        (Naming::TitleAuthor, Some(a)) => format!("{title} - {a}"),
        (Naming::AuthorTitle, Some(a)) => format!("{a} - {title}"),
        (Naming::SeriesTitle, _) => match (&m.series, m.series_index) {
            // "Saga 02.5 - Title": two digits, so they sort as they should.
            (Some(s), Some(n)) => format!("{s} {}{n} - {title}", if n < 10.0 { "0" } else { "" }),
            (Some(s), None) => format!("{s} - {title}"),
            _ => title.to_owned(),
        },
        (_, None) => title.to_owned(),
    };
    Some(short(&file_name(&name)))
}

/// File names hold 255 bytes; this leaves room for the rest of them.
fn short(name: &str) -> String {
    let mut end = name.len().min(200);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].trim_end_matches([' ', '.']).to_owned()
}

fn folders(b: &Book, layout: Layout) -> PathBuf {
    let mut at = PathBuf::new();
    if layout != Layout::None {
        at.push(short(&file_name(b.metadata.authors.first().map_or("Unknown author", String::as_str))));
    }
    if let (Layout::AuthorSeries, Some(s)) = (layout, &b.metadata.series) {
        at.push(short(&file_name(s)));
    }
    at
}

/// Upper and lower case are the same file on some systems.
fn key(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// What an order would do, step by step, without touching anything.
pub fn plan(lib: &Library, order: &Order) -> biblion_core::Result<Plan> {
    let mut plan = Plan::default();
    let mut taken: HashSet<String> = HashSet::new();
    for id in &order.books {
        let b = lib.get_book(*id)?;
        let from = PathBuf::from(&b.path);
        let (Some(dir), Some(old)) = (from.parent(), from.file_name()) else { continue };
        if !from.exists() {
            plan.missing += 1;
            continue;
        }
        let whole = from.is_dir();
        let (old_stem, ext) = if whole { (old.to_string_lossy().into_owned(), None) } else { split_name(&old.to_string_lossy()) };
        let name = stem(&b, order.naming).filter(|n| !n.is_empty()).unwrap_or(old_stem);
        let into = match (&order.folder, order.task) {
            (Some(f), Task::Copy | Task::Move) => f.join(folders(&b, order.layout)),
            _ => dir.to_path_buf(),
        };
        let called = |n: &str| into.join(match &ext {
            Some(e) => format!("{n}.{e}"),
            None => n.to_owned(),
        });
        let mut to = called(&name);
        if to == from {
            plan.same += 1;
            taken.insert(key(&to));
            continue;
        }
        // Another book has that name: "Title (2)".
        let mut n = 2;
        while taken.contains(&key(&to)) || (to.exists() && key(&to) != key(&from)) {
            to = called(&format!("{name} ({n})"));
            if to == from {
                break;
            }
            n += 1;
        }
        taken.insert(key(&to));
        if to == from {
            plan.same += 1;
            continue;
        }
        plan.bytes += size(&from);
        plan.steps.push(Step { id: *id, from, to });
    }
    Ok(plan)
}

/// "a.fb2.zip" is "a" and "fb2.zip"; other names split at the last dot.
fn split_name(name: &str) -> (String, Option<String>) {
    let lower = name.to_lowercase();
    if lower.ends_with(".fb2.zip") {
        let at = name.len() - ".fb2.zip".len();
        return (name[..at].to_owned(), Some(name[at + 1..].to_owned()));
    }
    match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_owned(), Some(e.to_owned())),
        _ => (name.to_owned(), None),
    }
}

/// Why a folder cannot take these books, if so.
pub fn unfit(order: &Order, formats: &[Format], roots: &[PathBuf], audio_roots: &[PathBuf]) -> Option<&'static str> {
    if order.task == Task::Rename {
        return None;
    }
    let Some(folder) = &order.folder else { return Some("Choose a folder") };
    if !folder.is_dir() {
        return Some("That folder does not exist");
    }
    let within = |list: &[PathBuf]| list.iter().any(|r| folder.starts_with(r));
    if order.task == Task::Copy {
        return (within(roots) || within(audio_roots)).then_some("That folder is already in your library, so the copies would show up as duplicates. Move the books instead, or choose a folder outside.");
    }
    let lost = formats.iter().any(|f| !within(if *f == Format::Audio { audio_roots } else { roots }));
    lost.then_some("Biblion would lose sight of the books there. Choose a folder inside your library, or add that one first in Settings → Library.")
}

/// A name next to the target, used while copying.
fn part(to: &Path) -> PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(".biblion-part");
    to.with_file_name(name)
}

fn discard(p: &Path) {
    let _ = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
}

fn copy_one(from: &Path, to: &Path) -> io::Result<()> {
    let tmp = part(to);
    discard(&tmp);
    copy_all(from, &tmp).and_then(|()| fs::rename(&tmp, to)).inspect_err(|_| discard(&tmp))
}

fn move_one(from: &Path, to: &Path) -> io::Result<()> {
    if same_drive(from, to.parent().unwrap_or(to)) {
        return fs::rename(from, to);
    }
    copy_one(from, to)?;
    if from.is_dir() { fs::remove_dir_all(from) } else { fs::remove_file(from) }
}

/// Carries out a plan. `moved` hears of each book that changed place, at once,
/// so the library always knows where its files are.
pub fn run(task: Task, steps: &[Step], cancel: &AtomicBool, mut moved: impl FnMut(&Step) -> Result<(), String>, mut progress: impl FnMut(usize)) -> Report {
    let mut report = Report::default();
    for (i, s) in steps.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            report.cancelled = true;
            break;
        }
        progress(i);
        let went = (|| {
            // Something can have appeared there since the plan was made.
            if s.to.exists() && key(&s.to) != key(&s.from) {
                return Err("There is already a file with that name".to_owned());
            }
            if let Some(dir) = s.to.parent() {
                fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            if task == Task::Copy {
                return copy_one(&s.from, &s.to).map_err(|e| e.to_string());
            }
            move_one(&s.from, &s.to).map_err(|e| e.to_string())?;
            moved(s)
        })();
        match went {
            Ok(()) => report.done += 1,
            Err(e) => report.failed.push((s.from.to_string_lossy().into_owned(), e)),
        }
    }
    report
}

/// The room a plan needs and the drive does not have, in bytes.
pub fn short_of(task: Task, plan: &Plan, folder: &Path) -> Option<u64> {
    let need: u64 = match task {
        Task::Copy => plan.bytes,
        _ => plan.steps.iter().filter(|s| !same_drive(&s.from, folder)).map(|s| size(&s.from)).sum(),
    };
    need.checked_sub(free_space(folder)?).filter(|n| *n > 0)
}

/// Removes the folders a move left empty, up to the library's own.
pub fn tidy(steps: &[Step], roots: &[PathBuf]) {
    for s in steps {
        let mut dir = s.from.parent();
        while let Some(d) = dir.filter(|d| roots.iter().any(|r| d.starts_with(r) && d != r)) {
            if fs::remove_dir(d).is_err() {
                break;
            }
            dir = d.parent();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use biblion_core::scanner::ScanOptions;
    use biblion_core::{BookQuery, Metadata};

    struct Fixture {
        _t: tempfile::TempDir,
        books: PathBuf,
        lib: Library,
        ids: Vec<BookId>,
    }

    fn words(of: &str) -> String {
        format!("Once upon a time there was {of}.\n").repeat(3000)
    }

    /// Three books by Ana Paz; two of them share a title.
    fn library() -> Fixture {
        let t = tempfile::tempdir().unwrap();
        let books = t.path().join("books");
        fs::create_dir_all(books.join("loose")).unwrap();
        for n in ["a", "b", "c"] {
            fs::write(books.join(format!("loose/{n}.txt")), words(n)).unwrap();
        }
        let lib = Library::open(t.path().join("data")).unwrap();
        lib.scan(&ScanOptions { roots: vec![books.clone()], ..Default::default() }, &|_| {}).unwrap();
        let mut ids = Vec::new();
        for (n, title, number) in [("a", "Tides", 1.0), ("b", "Tides", 2.0), ("c", "What: a storm?", 3.0)] {
            let id = lib.book_at(&books.join(format!("loose/{n}.txt"))).unwrap().unwrap();
            let m = Metadata { title: Some(title.into()), authors: vec!["Ana Paz".into()], series: Some("Sea".into()), series_index: Some(number), ..Default::default() };
            lib.update_metadata(id, m).unwrap();
            ids.push(id);
        }
        Fixture { _t: t, books, lib, ids }
    }

    fn order(f: &Fixture, task: Task, folder: Option<PathBuf>, naming: Naming, layout: Layout) -> Order {
        Order { task, books: f.ids.clone(), folder, naming, layout }
    }

    fn go(f: &Fixture, task: Task, steps: &[Step]) -> Report {
        run(task, steps, &AtomicBool::new(false), |s| f.lib.moved(s.id, &s.to).map_err(|e| e.to_string()), |_| {})
    }

    #[test]
    fn new_names_never_clash_and_can_be_undone() {
        let f = library();
        f.lib.set_progress(f.ids[0], "here", 0.5, false).unwrap();
        let p = plan(&f.lib, &order(&f, Task::Rename, None, Naming::TitleAuthor, Layout::None)).unwrap();
        let names: Vec<_> = p.steps.iter().map(|s| s.to.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names[..2], ["Tides - Ana Paz.txt", "Tides - Ana Paz (2).txt"]);
        assert!(!names[2].contains([':', '?']));
        assert_eq!(go(&f, Task::Rename, &p.steps).done, 3);
        // The library follows: same book, same place in it.
        let b = f.lib.get_book(f.ids[0]).unwrap();
        assert!(b.path.ends_with("Tides - Ana Paz.txt") && !b.missing);
        assert_eq!(b.progress.unwrap().percent, 0.5);
        f.lib.scan(&ScanOptions { roots: vec![f.books.clone()], ..Default::default() }, &|_| {}).unwrap();
        assert_eq!(f.lib.list_books(&BookQuery { limit: 10, ..Default::default() }).unwrap().total, 3);
        // Asked again, there is nothing to do.
        let again = plan(&f.lib, &order(&f, Task::Rename, None, Naming::TitleAuthor, Layout::None)).unwrap();
        assert_eq!((again.steps.len(), again.same), (0, 3));
        let back: Vec<Step> = p.steps.iter().rev().map(|s| Step { id: s.id, from: s.to.clone(), to: s.from.clone() }).collect();
        assert_eq!(go(&f, Task::Rename, &back).done, 3);
        assert!(f.books.join("loose/a.txt").exists());
    }

    #[test]
    fn moving_makes_the_folders_and_leaves_none_empty() {
        let f = library();
        let p = plan(&f.lib, &order(&f, Task::Move, Some(f.books.clone()), Naming::SeriesTitle, Layout::AuthorSeries)).unwrap();
        assert_eq!(go(&f, Task::Move, &p.steps).done, 3);
        tidy(&p.steps, std::slice::from_ref(&f.books));
        assert!(f.books.join("Ana Paz/Sea/Sea 01 - Tides.txt").exists());
        assert!(f.books.join("Ana Paz/Sea/Sea 02 - Tides.txt").exists());
        assert!(!f.books.join("loose").exists() && f.books.exists());
    }

    #[test]
    fn copies_leave_the_library_alone_and_overwrite_nothing() {
        let f = library();
        let usb = f.books.parent().unwrap().join("usb");
        fs::create_dir_all(&usb).unwrap();
        fs::write(usb.join("a.txt"), "mine").unwrap();
        let p = plan(&f.lib, &order(&f, Task::Copy, Some(usb.clone()), Naming::Keep, Layout::None)).unwrap();
        assert_eq!(go(&f, Task::Copy, &p.steps).done, 3);
        assert_eq!(fs::read_to_string(usb.join("a.txt")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(usb.join("a (2).txt")).unwrap(), words("a"));
        assert!(f.books.join("loose/a.txt").exists());
        assert!(f.lib.get_book(f.ids[0]).unwrap().path.ends_with("loose/a.txt"));
    }

    #[test]
    fn a_folder_is_checked_before() {
        let f = library();
        let outside = f.books.parent().unwrap().to_path_buf();
        let check = |task, folder: &Path| unfit(&order(&f, task, Some(folder.into()), Naming::Keep, Layout::None), &[Format::Txt], std::slice::from_ref(&f.books), &[]);
        assert!(check(Task::Move, &outside).is_some());
        assert!(check(Task::Move, &f.books).is_none());
        assert!(check(Task::Copy, &f.books).is_some());
        assert!(check(Task::Copy, &outside).is_none());
        assert!(check(Task::Copy, &outside.join("nowhere")).is_some());
    }
}
