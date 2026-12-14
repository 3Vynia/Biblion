//! The files of the voices that read aloud: Supertonic 3, made by Supertone
//! (OpenRAIL-M), in the smaller version of the project sherpa-onnx. They are
//! asked for once, when the user wants them, and checked before use. A
//! download that is stopped goes on from where it was.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::free::FreeError;
use crate::online::{Http, NetError};

pub const NAME: &str = "Hugging Face";
const MODEL: &str = "https://huggingface.co/csukuangfj2/sherpa-onnx-supertonic-3-tts-int8-2026-05-11/resolve/cca5a0e6c96e1d2c720986bf7e75fcc81dee3ae4/";
const LICENCE: &str = "https://huggingface.co/Supertone/supertonic-3/resolve/3cadd1ee6394adea1bd021217a0e650ede09a323/";

struct File {
    from: &'static str,
    name: &'static str,
    size: u64,
    sha256: &'static str,
}

const FILES: [File; 8] = [
    File { from: LICENCE, name: "LICENSE", size: 15_007, sha256: "0d944a9110fed9a9602d60e0423a272903e7bd21ab060490774efc77c2275e9f" },
    File { from: MODEL, name: "tts.json", size: 8_253, sha256: "42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09" },
    File { from: MODEL, name: "unicode_indexer.bin", size: 262_144, sha256: "8402ca48e5189a8950138580b0fff64db6f072f24ac07cd54ba8b2fbb9883b30" },
    File { from: MODEL, name: "voice.bin", size: 517_168, sha256: "67d5209b0ee8ce6c74105ffbe12fe6a7628aea3b4ba2fcb308a4a67938a93ce8" },
    File { from: MODEL, name: "duration_predictor.int8.onnx", size: 3_700_147, sha256: "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db" },
    File { from: MODEL, name: "vocoder.int8.onnx", size: 25_991_073, sha256: "e923d60f53f95eb1ce235f1dc33ec56d9c057823c96fa6f8acf98f32b0da6152" },
    File { from: MODEL, name: "text_encoder.int8.onnx", size: 36_416_150, sha256: "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff" },
    File { from: MODEL, name: "vector_estimator.int8.onnx", size: 78_400_833, sha256: "20cd86fa5c6effedfda0e7cffe5b0569ca401c440a0c3a1d72bf39286c0db3fd" },
];

#[derive(Debug, Serialize, PartialEq)]
pub struct Status {
    pub installed: bool,
    /// Bytes of the whole download, and how many are here already.
    pub size: u64,
    pub done: u64,
}

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("voices").join("supertonic-3")
}

fn part(dir: &Path, f: &File) -> PathBuf {
    dir.join(format!("{}.part", f.name))
}

fn len(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |m| m.len())
}

/// A file only gets its name once it has been checked.
fn ready(dir: &Path, f: &File) -> bool {
    len(&dir.join(f.name)) == f.size
}

pub fn status(dir: &Path) -> Status {
    let done = FILES.iter().map(|f| if ready(dir, f) { f.size } else { len(&part(dir, f)).min(f.size) }).sum();
    Status { installed: FILES.iter().all(|f| ready(dir, f)), size: FILES.iter().map(|f| f.size).sum(), done }
}

pub fn remove(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub fn download(dir: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
    let http = Http::new(NAME, Duration::ZERO);
    download_with(dir, &FILES, &|url, from| http.open_from(url, from), cancel, progress)
}

/// Opens an address from a byte on, and says where the answer really starts.
type Open<'a> = &'a dyn Fn(&str, u64) -> Result<(Box<dyn Read>, u64), NetError>;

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

fn get(dir: &Path, f: &File, open: Open, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
    let path = part(dir, f);
    let damaged = || FreeError::from(NetError::Invalid(NAME, "the file is damaged".into()));
    if len(&path) > f.size {
        fs::remove_file(&path)?;
    }
    let mut size = len(&path);
    if size < f.size {
        let (mut body, start) = open(&format!("{}{}", f.from, f.name), size)?;
        let mut out = if start == size && size > 0 { fs::OpenOptions::new().append(true).open(&path)? } else { fs::File::create(&path)? };
        size = if start == size { size } else { 0 };
        let mut buf = vec![0; 64 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(FreeError::Cancelled);
            }
            let n = match body.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(NetError::Offline(NAME, e.to_string()).into()),
            };
            size += n as u64;
            if size > f.size {
                drop(out);
                let _ = fs::remove_file(&path);
                return Err(damaged());
            }
            out.write_all(&buf[..n])?;
            progress(size);
        }
        out.sync_all()?;
        if size < f.size {
            return Err(NetError::Offline(NAME, "the connection was cut".into()).into());
        }
    }
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(&path)?, &mut hash)?;
    if format!("{:x}", hash.finalize()) != f.sha256 {
        let _ = fs::remove_file(&path);
        return Err(damaged());
    }
    Ok(fs::rename(path, dir.join(f.name))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const HELLO: File = File { from: "x/", name: "hello", size: 5, sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824" };

    fn serve<'a>(body: &'static [u8], asked: &'a RefCell<Vec<u64>>) -> impl Fn(&str, u64) -> Result<(Box<dyn Read>, u64), NetError> + 'a {
        move |url, from| {
            assert_eq!(url, "x/hello");
            asked.borrow_mut().push(from);
            Ok((Box::new(&body[from as usize..]), from))
        }
    }

    #[test]
    fn a_stopped_download_goes_on() {
        let (tmp, asked, go) = (tempfile::tempdir().unwrap(), RefCell::default(), AtomicBool::new(false));
        fs::write(tmp.path().join("hello.part"), "he").unwrap();
        download_with(tmp.path(), &[HELLO], &serve(b"hello", &asked), &go, &|_| {}).unwrap();
        assert_eq!(fs::read(tmp.path().join("hello")).unwrap(), b"hello");
        // What is here is not asked for again.
        download_with(tmp.path(), &[HELLO], &serve(b"hello", &asked), &go, &|_| {}).unwrap();
        assert_eq!(*asked.borrow(), [2]);
    }

    #[test]
    fn a_server_may_start_again() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("hello.part"), "he").unwrap();
        let whole: Open = &|_, _| Ok((Box::new(&b"hello"[..]), 0));
        download_with(tmp.path(), &[HELLO], whole, &AtomicBool::new(false), &|_| {}).unwrap();
        assert_eq!(fs::read(tmp.path().join("hello")).unwrap(), b"hello");
    }

    #[test]
    fn damaged_files_are_not_kept() {
        for body in [&b"hellO"[..], b"hello and more"] {
            let (tmp, asked) = (tempfile::tempdir().unwrap(), RefCell::default());
            assert!(download_with(tmp.path(), &[HELLO], &serve(body, &asked), &AtomicBool::new(false), &|_| {}).is_err());
            assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
        }
        // A cut connection keeps what came.
        let (tmp, asked) = (tempfile::tempdir().unwrap(), RefCell::default());
        assert!(download_with(tmp.path(), &[HELLO], &serve(b"hel", &asked), &AtomicBool::new(false), &|_| {}).is_err());
        assert_eq!(len(&tmp.path().join("hello.part")), 3);
    }

    #[test]
    fn cancelling_keeps_what_came() {
        let (tmp, asked) = (tempfile::tempdir().unwrap(), RefCell::default());
        assert!(matches!(download_with(tmp.path(), &[HELLO], &serve(b"hello", &asked), &AtomicBool::new(true), &|_| {}), Err(FreeError::Cancelled)));
        assert!(!tmp.path().join("hello").exists());
    }

    /// The real files: `cargo test live_voice -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_voice() {
        let tmp = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR").to_owned() + "/../../../target/tmp").unwrap();
        let cancel = AtomicBool::new(false);
        let stop = |n| cancel.store(n > 20_000_000, Ordering::Relaxed);
        assert!(matches!(download(tmp.path(), &cancel, &stop), Err(FreeError::Cancelled)));
        let half = status(tmp.path());
        println!("{half:?}");
        assert!(!half.installed && half.done > 20_000_000);
        let first = RefCell::new(None);
        download(tmp.path(), &AtomicBool::new(false), &|n| {
            first.borrow_mut().get_or_insert(n);
        })
        .unwrap();
        assert!(status(tmp.path()).installed);
    }
}
