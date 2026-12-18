//! Changing where a download service keeps its things. Only what Biblion
//! downloaded itself (it keeps a list) ever moves: a service folder may be
//! one of the user's own, full of their books, and those are never touched.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::folders::Service;
use crate::location::copy_all;

const LIST: &str = "downloaded.json";

type Lists = BTreeMap<Service, BTreeSet<PathBuf>>;

/// What each service downloaded, file by file (a folder for audiobooks).
pub fn downloaded(data_dir: &Path) -> Lists {
    let mut lists: Lists = fs::read(data_dir.join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // Manga chapters were noted on their own before this list existed.
    lists.entry(Service::Manga).or_default().extend(crate::manga::saved(data_dir).into_values());
    lists
}

fn save(data_dir: &Path, lists: &Lists) -> io::Result<()> {
    let file = data_dir.join(LIST);
    let tmp = file.with_extension("json.new");
    fs::write(&tmp, serde_json::to_vec_pretty(lists).map_err(io::Error::other)?)?;
    fs::rename(tmp, file)
}

/// Notes a download, so it can follow its folder later.
pub fn remember(data_dir: &Path, service: Service, path: &Path) {
    let mut lists = downloaded(data_dir);
    lists.entry(service).or_default().insert(path.to_path_buf());
    if let Err(e) = save(data_dir, &lists) {
        tracing::warn!("the download was not noted: {e}");
    }
}

pub fn size(path: &Path) -> u64 {
    if path.is_dir() {
        fs::read_dir(path).map(|r| r.flatten().map(|e| size(&e.path())).sum()).unwrap_or(0)
    } else {
        fs::metadata(path).map(|m| m.len()).unwrap_or(0)
    }
}

/// Follows downloads the user moved or renamed from Biblion.
pub fn follow(data_dir: &Path, steps: &[(PathBuf, PathBuf)]) -> io::Result<()> {
    let to: BTreeMap<&PathBuf, &PathBuf> = steps.iter().map(|(a, b)| (a, b)).collect();
    let mut lists = downloaded(data_dir);
    for list in lists.values_mut() {
        *list = std::mem::take(list).into_iter().map(|p| to.get(&p).map_or(p.clone(), |t| (*t).clone())).collect();
    }
    let mut chapters = crate::manga::saved(data_dir);
    for p in chapters.values_mut() {
        if let Some(t) = to.get(p) {
            *p = (*t).clone();
        }
    }
    save(data_dir, &lists)?;
    crate::manga::write_saved(data_dir, &chapters)
}

/// What would move with a service: its downloads still in `folder`.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Plan {
    pub count: usize,
    pub bytes: u64,
}

fn movable(data_dir: &Path, service: Service, folder: &Path) -> Vec<PathBuf> {
    downloaded(data_dir).remove(&service).unwrap_or_default().into_iter().filter(|p| p.starts_with(folder) && p.exists()).collect()
}

pub fn plan(data_dir: &Path, service: Service, folder: &Path) -> Plan {
    let items = movable(data_dir, service, folder);
    Plan { count: items.len(), bytes: items.iter().map(|p| size(p)).sum() }
}

/// Free space where `path` is (or would be).
pub fn free_space(path: &Path) -> Option<u64> {
    let mut at = path;
    while !at.exists() {
        at = at.parent()?;
    }
    space_at(at)
}

#[cfg(unix)]
fn space_at(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
}

#[cfg(windows)]
fn space_at(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    let ok = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Moved {
    pub moved: usize,
    /// Already something with that name in the new folder: left as it was.
    pub kept: usize,
}

/// Moves the service's own downloads from `from` to `to`, keeping the same
/// layout inside, and updates what Biblion noted about them.
pub fn bring(data_dir: &Path, service: Service, from: &Path, to: &Path) -> io::Result<Moved> {
    let items = movable(data_dir, service, from);
    let need: u64 = items.iter().map(|p| size(p)).sum();
    if let Some(free) = free_space(to) {
        // Same drive: a rename needs no room. Otherwise, the room to copy.
        if need > free && !same_drive(from, to) {
            return Err(io::Error::other(format!("There is not enough free space in {} ({} more needed)", to.display(), need - free)));
        }
    }
    let mut lists = downloaded(data_dir);
    let mut saved = crate::manga::saved(data_dir);
    let mut report = Moved::default();
    for item in items {
        let Ok(inside) = item.strip_prefix(from) else { continue };
        let target = to.join(inside);
        if target.exists() {
            report.kept += 1;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        if fs::rename(&item, &target).is_err() {
            let part = target.with_extension("moving");
            copy_all(&item, &part)?;
            fs::rename(&part, &target)?;
            if item.is_dir() { fs::remove_dir_all(&item)? } else { fs::remove_file(&item)? }
        }
        let list = lists.entry(service).or_default();
        list.remove(&item);
        list.insert(target.clone());
        for p in saved.values_mut().filter(|p| **p == item) {
            *p = target.clone();
        }
        // Folders left empty behind it go too, up to the old service folder.
        let mut dir = item.parent();
        while let Some(d) = dir.filter(|d| d.starts_with(from) && *d != from) {
            if fs::remove_dir(d).is_err() {
                break;
            }
            dir = d.parent();
        }
        report.moved += 1;
    }
    save(data_dir, &lists)?;
    if service == Service::Manga {
        crate::manga::write_saved(data_dir, &saved)?;
    }
    Ok(report)
}

pub fn same_drive(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let dev = |p: &Path| {
            let mut at = p;
            while !at.exists() {
                at = at.parent()?;
            }
            fs::metadata(at).ok().map(|m| m.dev())
        };
        dev(a).is_some() && dev(a) == dev(b)
    }
    #[cfg(not(unix))]
    {
        let root = |p: &Path| p.components().next().map(|c| c.as_os_str().to_ascii_lowercase());
        root(a).is_some() && root(a) == root(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_biblion_downloaded_moves() {
        let t = tempfile::tempdir().unwrap();
        let (data, old, new) = (t.path().join("data"), t.path().join("Comics"), t.path().join("Biblion/Manga"));
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(old.join("Berserk")).unwrap();
        fs::create_dir_all(old.join("Mine")).unwrap();
        fs::write(old.join("Berserk/Berserk - Chapter 001.cbz"), b"one").unwrap();
        fs::write(old.join("Mine/my comic.cbz"), b"mine").unwrap();
        crate::manga::remember(&data, "7", &old.join("Berserk/Berserk - Chapter 001.cbz")).unwrap();

        assert_eq!(plan(&data, Service::Manga, &old), Plan { count: 1, bytes: 3 });
        let moved = bring(&data, Service::Manga, &old, &new).unwrap();
        assert_eq!(moved, Moved { moved: 1, kept: 0 });
        assert_eq!(fs::read(new.join("Berserk/Berserk - Chapter 001.cbz")).unwrap(), b"one");
        // The user's own comic, and its folder, stay.
        assert!(old.join("Mine/my comic.cbz").exists());
        // The emptied series folder goes; the old folder itself stays.
        assert!(!old.join("Berserk").exists());
        assert!(old.is_dir());
        // Biblion knows where the chapter is now.
        assert_eq!(crate::manga::saved(&data)["7"], new.join("Berserk/Berserk - Chapter 001.cbz"));
        assert_eq!(plan(&data, Service::Manga, &old).count, 0);
    }

    #[test]
    fn nothing_is_overwritten() {
        let t = tempfile::tempdir().unwrap();
        let (data, old, new) = (t.path().join("data"), t.path().join("old"), t.path().join("new"));
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(old.join("A")).unwrap();
        fs::create_dir_all(new.join("A")).unwrap();
        fs::write(old.join("A/b.epub"), b"ours").unwrap();
        fs::write(new.join("A/b.epub"), b"theirs").unwrap();
        remember(&data, Service::Gutenberg, &old.join("A/b.epub"));
        assert_eq!(bring(&data, Service::Gutenberg, &old, &new).unwrap(), Moved { moved: 0, kept: 1 });
        assert_eq!(fs::read(new.join("A/b.epub")).unwrap(), b"theirs");
        assert_eq!(fs::read(old.join("A/b.epub")).unwrap(), b"ours");
    }

    #[test]
    fn free_space_is_known() {
        assert!(free_space(&std::env::temp_dir().join("not/yet")).is_some_and(|n| n > 0));
    }
}
