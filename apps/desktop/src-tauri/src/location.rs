//! Where Biblion keeps its things: one folder chosen by the user (the
//! "Biblion folder"), with `Books`, `Audiobooks`, `Manga` for downloads and
//! `Data` for the library's own files. A small note in the system's config
//! folder says where it is, so it can live on any drive.
//!
//! Before it is chosen, the data stays where earlier versions kept it (the
//! system's app data folder). Choosing it moves the data at the next start,
//! before anything opens it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DATA: &str = "Data";
pub const BOOKS: &str = "Books";
pub const AUDIOBOOKS: &str = "Audiobooks";
pub const MANGA: &str = "Manga";

/// What Biblion itself writes in its data folder. Only these move: the rest
/// (the web view's own caches) belongs to the system's app folder.
const OURS: &[&str] = &[
    "library.db",
    "library.db-wal",
    "library.db-shm",
    "settings.json",
    "downloads.json",
    "manga-saved.json",
    "downloaded.json",
    "covers",
    "dictionaries",
    "voices",
    "backups",
    "suwayomi",
    "manga-pages",
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub home: PathBuf,
    /// Data to bring into `home/Data` at the next start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_from: Option<PathBuf>,
}

fn note_path(config_dir: &Path) -> PathBuf {
    config_dir.join("location.json")
}

pub fn read_note(config_dir: &Path) -> Option<Note> {
    fs::read(note_path(config_dir)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

pub fn write_note(config_dir: &Path, note: &Note) -> io::Result<()> {
    fs::create_dir_all(config_dir)?;
    let path = note_path(config_dir);
    let tmp = path.with_extension("json.new");
    fs::write(&tmp, serde_json::to_vec_pretty(note).map_err(io::Error::other)?)?;
    fs::rename(tmp, path)
}

/// How this start found things.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    /// No Biblion folder yet: data where earlier versions kept it.
    NotChosen { data: PathBuf },
    Ready { home: PathBuf, data: PathBuf },
    /// The note points to a folder that is not there (an unplugged drive).
    Missing { home: PathBuf },
}

/// Reads the note, and first brings the data over if a move is waiting.
/// A move that fails leaves everything where it was, and says why.
pub fn resolve(config_dir: &Path, legacy: &Path) -> (Found, Option<String>) {
    let Some(mut note) = read_note(config_dir) else {
        return (Found::NotChosen { data: legacy.to_path_buf() }, None);
    };
    let data = note.home.join(DATA);
    let mut trouble = None;
    if let Some(from) = note.move_from.take() {
        if !note.home.is_dir() {
            return (Found::Missing { home: note.home }, None);
        }
        match move_data(&from, &data) {
            Ok(()) => {
                if let Err(e) = write_note(config_dir, &note) {
                    tracing::warn!("the location note was not updated: {e}");
                }
            }
            Err(e) => {
                trouble = Some(format!("Biblion's data could not be moved to {}: {e}", data.display()));
                // Back to the old place, so nothing is lost or split.
                let _ = fs::remove_file(note_path(config_dir));
                return (Found::NotChosen { data: from }, trouble);
            }
        }
    }
    if !data.is_dir() && !note.home.is_dir() {
        return (Found::Missing { home: note.home }, trouble);
    }
    (Found::Ready { home: note.home, data }, trouble)
}

/// Moves Biblion's own files from `from` into `to`. Renaming is instant on
/// the same drive; across drives everything is copied first and the
/// originals are deleted only once all of it arrived.
pub fn move_data(from: &Path, to: &Path) -> io::Result<()> {
    if from == to {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    // What is only in `to` already came, in a move that was cut short: it is
    // not looked at again. Something in both places is never overwritten.
    let names: Vec<&str> = OURS.iter().copied().filter(|n| from.join(n).exists()).collect();
    for n in &names {
        if to.join(n).exists() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} is there already", to.join(n).display())));
        }
    }
    for n in OURS {
        let _ = remove_any(&to.join(format!("{n}.moving")));
    }
    let renamed: Vec<&str> = names.iter().copied().take_while(|n| fs::rename(from.join(n), to.join(n)).is_ok()).collect();
    let rest = &names[renamed.len()..];
    if rest.is_empty() {
        return Ok(());
    }
    // Another drive: copy what is left, under a temporary name.
    let copied = (|| -> io::Result<()> {
        for n in rest {
            copy_all(&from.join(n), &to.join(format!("{n}.moving")))?;
        }
        for n in rest {
            fs::rename(to.join(format!("{n}.moving")), to.join(n))?;
        }
        Ok(())
    })();
    if let Err(e) = copied {
        for n in rest {
            let _ = remove_any(&to.join(format!("{n}.moving")));
            let _ = remove_any(&to.join(n));
        }
        // What was renamed goes back, so the old place is whole again.
        for n in &renamed {
            let _ = fs::rename(to.join(n), from.join(n));
        }
        return Err(e);
    }
    for n in rest {
        let _ = remove_any(&from.join(n));
    }
    Ok(())
}

fn remove_any(path: &Path) -> io::Result<()> {
    if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }
}

/// Copies a file or a folder, checking each file arrived whole.
pub fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        let n = fs::copy(from, to)?;
        if n != fs::metadata(from)?.len() {
            return Err(io::Error::other(format!("{} was not copied whole", from.display())));
        }
        Ok(())
    }
}

/// The folder suggested the first time: "Biblion" in the user's home.
pub fn suggested(home_dir: &Path) -> PathBuf {
    home_dir.join("Biblion")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(dir: &Path) {
        fs::create_dir_all(dir.join("covers/ab")).unwrap();
        fs::write(dir.join("covers/ab/1.jpg"), b"cover").unwrap();
        fs::write(dir.join("library.db"), b"db").unwrap();
        fs::write(dir.join("settings.json"), b"{}").unwrap();
        fs::create_dir_all(dir.join("WebKitCache")).unwrap();
    }

    #[test]
    fn first_start_keeps_the_old_place() {
        let t = tempfile::tempdir().unwrap();
        let (found, trouble) = resolve(&t.path().join("config"), &t.path().join("old"));
        assert_eq!(found, Found::NotChosen { data: t.path().join("old") });
        assert!(trouble.is_none());
    }

    #[test]
    fn a_waiting_move_brings_only_our_files() {
        let t = tempfile::tempdir().unwrap();
        let (config, old, home) = (t.path().join("config"), t.path().join("old"), t.path().join("Biblion"));
        fill(&old);
        fs::create_dir_all(&home).unwrap();
        write_note(&config, &Note { home: home.clone(), move_from: Some(old.clone()) }).unwrap();

        let (found, trouble) = resolve(&config, &old);
        assert!(trouble.is_none(), "{trouble:?}");
        assert_eq!(found, Found::Ready { home: home.clone(), data: home.join(DATA) });
        assert_eq!(fs::read(home.join("Data/covers/ab/1.jpg")).unwrap(), b"cover");
        assert_eq!(fs::read(home.join("Data/library.db")).unwrap(), b"db");
        assert!(!old.join("library.db").exists());
        // The web view's caches stay with the system.
        assert!(old.join("WebKitCache").is_dir());
        assert!(!home.join("Data/WebKitCache").exists());
        // Done once: the note forgets the move.
        assert_eq!(read_note(&config).unwrap().move_from, None);
    }

    #[test]
    fn nothing_is_overwritten() {
        let t = tempfile::tempdir().unwrap();
        let (old, data) = (t.path().join("old"), t.path().join("Biblion/Data"));
        fill(&old);
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("library.db"), b"other").unwrap();
        assert!(move_data(&old, &data).is_err());
        assert_eq!(fs::read(old.join("library.db")).unwrap(), b"db");
        assert_eq!(fs::read(data.join("library.db")).unwrap(), b"other");
        assert!(old.join("covers/ab/1.jpg").exists());
    }

    #[test]
    fn a_move_cut_short_goes_on() {
        let t = tempfile::tempdir().unwrap();
        let (config, old, home) = (t.path().join("config"), t.path().join("old"), t.path().join("Biblion"));
        fill(&old);
        // The first start was stopped after the covers had gone.
        fs::create_dir_all(home.join("Data")).unwrap();
        fs::rename(old.join("covers"), home.join("Data/covers")).unwrap();
        fs::create_dir_all(home.join("Data/library.db.moving")).unwrap();
        write_note(&config, &Note { home: home.clone(), move_from: Some(old.clone()) }).unwrap();
        let (found, trouble) = resolve(&config, &old);
        assert!(trouble.is_none(), "{trouble:?}");
        assert_eq!(found, Found::Ready { home: home.clone(), data: home.join(DATA) });
        assert!(home.join("Data/covers/ab/1.jpg").exists());
        assert_eq!(fs::read(home.join("Data/library.db")).unwrap(), b"db");
    }

    #[test]
    fn a_failed_move_goes_back_to_the_old_place() {
        let t = tempfile::tempdir().unwrap();
        let (config, old, home) = (t.path().join("config"), t.path().join("old"), t.path().join("Biblion"));
        fill(&old);
        fs::create_dir_all(home.join("Data")).unwrap();
        fs::write(home.join("Data/settings.json"), b"theirs").unwrap();
        write_note(&config, &Note { home, move_from: Some(old.clone()) }).unwrap();
        let (found, trouble) = resolve(&config, &old);
        assert_eq!(found, Found::NotChosen { data: old.clone() });
        assert!(trouble.is_some());
        assert!(read_note(&config).is_none());
        assert!(old.join("library.db").exists());
    }

    #[test]
    fn an_unplugged_drive_is_noticed() {
        let t = tempfile::tempdir().unwrap();
        let config = t.path().join("config");
        write_note(&config, &Note { home: t.path().join("gone"), move_from: None }).unwrap();
        assert_eq!(resolve(&config, t.path()).0, Found::Missing { home: t.path().join("gone") });
    }

    /// A trial on a copy of real data: MOVE_FROM and MOVE_TO name the folders.
    #[test]
    #[ignore]
    fn move_a_real_copy() {
        let (from, to) = (PathBuf::from(std::env::var("MOVE_FROM").unwrap()), PathBuf::from(std::env::var("MOVE_TO").unwrap()));
        move_data(&from, &to).unwrap();
        assert!(to.join("library.db").is_file());
        assert!(!from.join("library.db").exists());
    }

    #[test]
    fn copies_arrive_whole() {
        let t = tempfile::tempdir().unwrap();
        fill(&t.path().join("a"));
        copy_all(&t.path().join("a"), &t.path().join("b")).unwrap();
        assert_eq!(fs::read(t.path().join("b/covers/ab/1.jpg")).unwrap(), b"cover");
    }
}
