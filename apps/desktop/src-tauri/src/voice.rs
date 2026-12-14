//! The files of the voices that read aloud, listed in `voices.json`:
//! Supertonic 3 by Supertone (OpenRAIL-M), in the smaller version of the
//! project sherpa-onnx; Kokoro by hexgrad and the pronunciations of Misaki
//! (Apache 2.0); and Pocket TTS by Kyutai (CC BY 4.0), one for each language.
//! They are asked for once, when the user wants them, and checked before use.
//! A download that is stopped goes on from where it was.

use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::LazyLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::downloads::{fetch, len, part, Open, Want};
use crate::free::FreeError;
use crate::online::{Http, NetError};

pub const NAME: &str = "Hugging Face";

#[derive(Deserialize)]
struct File {
    url: String,
    name: String,
    size: u64,
    sha256: String,
    /// A model of Pocket TTS, to be made lighter once it is here.
    #[serde(default)]
    shrink: bool,
}

/// Voices that are downloaded together.
#[derive(Deserialize)]
pub struct Pack {
    id: String,
    files: Vec<File>,
}

static PACKS: LazyLock<Vec<Pack>> = LazyLock::new(|| serde_json::from_str(include_str!("voices.json")).expect("voices.json"));

pub fn pack(id: &str) -> Option<&'static Pack> {
    PACKS.iter().find(|p| p.id == id)
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Status {
    pub id: &'static str,
    pub installed: bool,
    /// Bytes of the whole download, and how many are here already.
    pub size: u64,
    pub done: u64,
}

impl Pack {
    pub fn dir(&self, data_dir: &Path) -> PathBuf {
        data_dir.join("voices").join(&self.id)
    }

    pub fn status(&'static self, data_dir: &Path) -> Status {
        let dir = self.dir(data_dir);
        let done = self.files.iter().map(|f| here(&dir, f)).sum();
        Status { id: &self.id, installed: self.files.iter().all(|f| ready(&dir, f)), size: self.size(), done }
    }

    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn remove(&self, data_dir: &Path) -> io::Result<()> {
        match fs::remove_dir_all(self.dir(data_dir)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    pub fn download(&self, data_dir: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
        let http = Http::new(NAME, Duration::ZERO);
        download_with(&self.dir(data_dir), &self.files, &|ask| http.open(ask), cancel, progress)
    }
}

pub fn status(data_dir: &Path) -> Vec<Status> {
    PACKS.iter().map(|p| p.status(data_dir)).collect()
}

/// A file that came whole, before it is checked.
fn unchecked(dir: &Path, f: &File) -> PathBuf {
    dir.join(format!("{}.new", f.name))
}

/// Bytes of a file that are here.
fn here(dir: &Path, f: &File) -> u64 {
    let path = unchecked(dir, f);
    [len(&dir.join(&f.name)), len(&path), len(&part(&path))].into_iter().max().unwrap_or(0).min(f.size)
}

/// A file only gets its name once it has been checked.
fn ready(dir: &Path, f: &File) -> bool {
    len(&dir.join(&f.name)) == f.size
}

fn download_with(dir: &Path, files: &[File], open: Open, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
    fs::create_dir_all(dir)?;
    let mut before = 0;
    for f in files {
        if !ready(dir, f) {
            get(dir, f, open, cancel, &|n| progress(before + n))?;
        }
        before += f.size;
        progress(before);
    }
    Ok(())
}

/// The file waits under another name until it has been checked.
fn get(dir: &Path, f: &File, open: Open, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
    let path = unchecked(dir, f);
    // Begun by a version that named it in another way.
    let _ = fs::rename(dir.join(format!("{}.part", f.name)), part(&path));
    fetch(open, &Want { source: NAME, url: &f.url, magic: b"", checked: true }, &path, cancel, progress)?;
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(&path)?, &mut hash)?;
    if len(&path) != f.size || format!("{:x}", hash.finalize()) != f.sha256 {
        let _ = fs::remove_file(&path);
        return Err(NetError::Invalid(NAME, "the file is damaged".into()).into());
    }
    if f.shrink && !shrink(&path)? {
        let _ = fs::remove_file(&path);
        return Err(NetError::Invalid(NAME, "the file is damaged".into()).into());
    }
    Ok(fs::rename(path, dir.join(&f.name))?)
}

/// Pocket TTS keeps room for 1000 steps of memory, and copies and looks at all
/// of it at each one. A sentence never takes more than `biblion_voice::ROOM`:
/// with that it says exactly the same, faster and with less memory. The size
/// is written in a few places of the file, the same number of them in all.
fn shrink(path: &Path) -> io::Result<bool> {
    const BEFORE: [u8; 5] = [0x0A, 3, 8, 0xE8, 7];
    const PLACES: usize = 12;
    let mut file = fs::OpenOptions::new().read(true).write(true).open(path)?;
    let (mut found, mut at, mut block) = (Vec::new(), 0u64, vec![0; 1 << 20]);
    let mut kept = 0;
    loop {
        let n = file.read(&mut block[kept..])?;
        if n == 0 {
            break;
        }
        let full = kept + n;
        found.extend(block[..full].windows(BEFORE.len()).enumerate().filter(|(_, w)| *w == BEFORE).map(|(i, _)| at + i as u64));
        // The end of this block may be the start of one.
        let next = full.saturating_sub(BEFORE.len() - 1);
        block.copy_within(next..full, 0);
        (at, kept) = (at + next as u64, full - next);
    }
    if found.len() != PLACES {
        return Ok(false);
    }
    let room = biblion_voice::ROOM;
    for place in found {
        file.seek(SeekFrom::Start(place + 3))?;
        file.write_all(&[room as u8 & 127 | 128, (room >> 7) as u8])?;
    }
    file.sync_all()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::tests::server;
    use std::cell::RefCell;
    use std::sync::atomic::Ordering;

    fn hello() -> File {
        File { url: "x/hello".into(), name: "hello".into(), size: 5, sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into(), shrink: false }
    }

    #[test]
    fn the_list_is_right() {
        assert_eq!(PACKS.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["supertonic-3", "kokoro", "pocket-es", "pocket-en", "pocket-de", "pocket-it", "pocket-pt"]);
        for f in PACKS.iter().flat_map(|p| &p.files) {
            // Always the same file: never "main".
            assert!(f.url.starts_with("https://") && !f.url.contains("/main/") && f.sha256.len() == 64 && f.size > 0, "{}", f.url);
            assert!(!f.name.contains(['/', '\\']) && f.shrink == (f.name == "flow_lm_main.onnx"));
        }
    }

    #[test]
    fn a_model_is_made_lighter() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("model");
        let mut model = vec![7u8; 3 << 20];
        // One of them between two blocks.
        for i in 0..12 {
            let at = (1 << 20) - 2 + i * 100;
            model[at..at + 5].copy_from_slice(&[0x0A, 3, 8, 0xE8, 7]);
        }
        fs::write(&path, &model).unwrap();
        assert!(shrink(&path).unwrap());
        let now = fs::read(&path).unwrap();
        let changed = model.iter().zip(&now).filter(|(a, b)| a != b).count();
        assert_eq!((now.len(), changed), (model.len(), 24));
        assert_eq!(now[(1 << 20) - 2..][..5], [0x0A, 3, 8, 0xE0, 3]);
        assert!(!shrink(&path).unwrap());
    }

    #[test]
    fn a_stopped_download_goes_on() {
        let (tmp, asked, go) = (tempfile::tempdir().unwrap(), RefCell::default(), AtomicBool::new(false));
        fs::write(part(&unchecked(tmp.path(), &hello())), "he").unwrap();
        download_with(tmp.path(), &[hello()], &server(b"hello", 9, None, &asked), &go, &|_| {}).unwrap();
        assert_eq!(fs::read(tmp.path().join("hello")).unwrap(), b"hello");
        // What is here is not asked for again.
        download_with(tmp.path(), &[hello()], &server(b"hello", 9, None, &asked), &go, &|_| {}).unwrap();
        assert_eq!(*asked.borrow(), [2]);
    }

    #[test]
    fn damaged_files_are_not_kept() {
        for body in [&b"hellO"[..], b"hello and more"] {
            let (tmp, asked) = (tempfile::tempdir().unwrap(), RefCell::default());
            assert!(download_with(tmp.path(), &[hello()], &server(body, 99, None, &asked), &AtomicBool::new(false), &|_| {}).is_err());
            assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
        }
    }

    /// The real files: `VOICE_PACK=kokoro cargo test live_voice -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_voice() {
        let tmp = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR").to_owned() + "/../../../target/tmp").unwrap();
        let pack = pack(&std::env::var("VOICE_PACK").unwrap_or("supertonic-3".into())).unwrap();
        let cancel = AtomicBool::new(false);
        let stop = |n| cancel.store(n > 20_000_000, Ordering::Relaxed);
        assert!(matches!(pack.download(tmp.path(), &cancel, &stop), Err(FreeError::Cancelled)));
        let half = pack.status(tmp.path());
        println!("{half:?}");
        assert!(!half.installed && half.done > 20_000_000);
        pack.download(tmp.path(), &AtomicBool::new(false), &|_| {}).unwrap();
        assert!(pack.status(tmp.path()).installed);
        if let Ok(keep) = std::env::var("KEEP") {
            fs::rename(pack.dir(tmp.path()), keep).unwrap();
        }
    }
}
