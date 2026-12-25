//! Small persistent app settings (library folders), stored as JSON next to
//! the database. Writes are atomic (temp file + rename) so a crash can never
//! leave a half-written file behind.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::free::Source;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Library folders, canonicalised and never nested inside each other.
    pub roots: Vec<PathBuf>,
    /// Folders with audiobooks, kept like `roots` but apart from them: audio
    /// is only taken for a book in these.
    pub audio_roots: Vec<PathBuf>,
    /// Reader preferences (theme, font…). Owned and validated by the UI;
    /// stored as-is so new options don't need a backend change.
    pub reader: Option<serde_json::Value>,
    /// Interface preferences (theme, sidebar…), also owned by the UI.
    pub ui: Option<serde_json::Value>,
    /// Reading ambience (soundscape, textures, scenes), owned by the UI.
    pub ambience: Option<serde_json::Value>,
    /// Rescan the library folders when files change (on unless turned off).
    pub watch_folders: Option<bool>,
    /// A daily backup in the data folder (on unless turned off).
    pub auto_backup: Option<bool>,
    /// The user's music folder, for the ambience.
    pub music_folder: Option<PathBuf>,
    /// Look up book details on Open Library when asked (off unless turned on).
    pub online_metadata: Option<bool>,
    /// Look comics up in the Grand Comics Database too (off unless turned on).
    pub online_comics: Option<bool>,
    /// List and download dictionaries from FreeDict (off unless turned on).
    pub online_dictionaries: Option<bool>,
    /// Download the voices that read aloud (off unless turned on).
    pub online_voices: Option<bool>,
    /// Where free books may be looked for (nowhere unless turned on).
    pub free_sources: BTreeSet<Source>,
    /// Open the OPDS catalogues below (off unless turned on).
    pub online_catalogs: Option<bool>,
    /// OPDS catalogues the user added; Biblion brings none.
    pub catalogs: Vec<crate::opds::Catalog>,
    /// Download and run the manga engine and its sources (off unless turned on).
    pub online_manga: Option<bool>,
    /// Photos and biographies of authors from Wikipedia (off unless turned on).
    pub online_authors: Option<bool>,
    /// The folder of each download service, chosen by the user.
    pub download_folders: std::collections::BTreeMap<crate::folders::Service, PathBuf>,
    /// Look for a new version of Biblion at each start (off unless turned on).
    pub check_updates: Option<bool>,
    /// The Biblion folder of this start (from the location note, never saved).
    #[serde(skip)]
    pub biblion_folder: Option<PathBuf>,
}

/// A new file that only its owner can read and write. On Windows the user's
/// own folders already keep it from other users.
fn private_file(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

impl Settings {
    pub fn watching(&self) -> bool {
        self.watch_folders.unwrap_or(true)
    }

    /// The folders the watcher should follow: books, audiobooks.
    pub fn watched_roots(&self) -> (Vec<PathBuf>, Vec<PathBuf>) {
        if self.watching() { (self.roots.clone(), self.audio_roots.clone()) } else { Default::default() }
    }
}

impl Settings {
    /// Loads settings; a missing or unreadable file yields the defaults
    /// (and the broken file is kept aside for inspection).
    pub fn load(path: &Path) -> Settings {
        let Ok(text) = fs::read_to_string(path) else { return Settings::default() };
        // Files saved by older versions were readable by everyone.
        #[cfg(unix)]
        let _ = fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600));
        match serde_json::from_str(&text) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("ignoring corrupt settings file {}: {e}", path.display());
                let _ = fs::rename(path, path.with_extension("json.corrupt"));
                Settings::default()
            }
        }
    }

    /// Readable only by the user: it can hold the passwords of catalogs.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("json.tmp");
        let _ = fs::remove_file(&tmp);
        let mut file = private_file(&tmp)?;
        io::Write::write_all(&mut file, &serde_json::to_vec_pretty(self).map_err(io::Error::other)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp, path)
    }

    /// Adds a library folder. Returns an error message for the UI when the
    /// folder is invalid or already covered by another root. When the new
    /// folder contains existing roots, they are replaced by it, so no file is
    /// ever walked twice.
    pub fn add_root(&mut self, path: &Path) -> Result<PathBuf, String> {
        add_folder(&mut self.roots, path)
    }

    pub fn remove_root(&mut self, path: &Path) -> bool {
        remove_folder(&mut self.roots, path)
    }

    pub fn add_audio_root(&mut self, path: &Path) -> Result<PathBuf, String> {
        add_folder(&mut self.audio_roots, path)
    }

    pub fn remove_audio_root(&mut self, path: &Path) -> bool {
        remove_folder(&mut self.audio_roots, path)
    }
}

fn add_folder(folders: &mut Vec<PathBuf>, path: &Path) -> Result<PathBuf, String> {
    let path = path
        .canonicalize()
        .map_err(|e| format!("Cannot open folder {}: {e}", path.display()))?;
    if !path.is_dir() {
        return Err(format!("{} is not a folder", path.display()));
    }
    if let Some(parent) = folders.iter().find(|r| path.starts_with(r)) {
        return Err(format!("{} is already part of the library ({})", path.display(), parent.display()));
    }
    folders.retain(|r| !r.starts_with(&path));
    folders.push(path.clone());
    folders.sort();
    Ok(path)
}

fn remove_folder(folders: &mut Vec<PathBuf>, path: &Path) -> bool {
    let before = folders.len();
    folders.retain(|r| r != path);
    folders.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_are_canonical_and_never_nested() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a");
        let a_sub = a.join("sub");
        let b = tmp.path().join("b");
        fs::create_dir_all(&a_sub).unwrap();
        fs::create_dir_all(&b).unwrap();

        let mut s = Settings::default();
        s.add_root(&a_sub).unwrap();
        s.add_root(&b).unwrap();
        // The parent replaces the nested root.
        s.add_root(&a.join("sub/..")).unwrap();
        assert_eq!(s.roots, vec![a.canonicalize().unwrap(), b.canonicalize().unwrap()]);
        // A folder inside an existing root is rejected.
        assert!(s.add_root(&a_sub).unwrap_err().contains("already part"));
        // A file or a missing path is rejected.
        fs::write(tmp.path().join("f.epub"), b"x").unwrap();
        assert!(s.add_root(&tmp.path().join("f.epub")).is_err());
        assert!(s.add_root(&tmp.path().join("nope")).is_err());

        // Audiobook folders are a list of their own: one may be inside a root.
        let audio = s.add_audio_root(&a_sub).unwrap();
        assert!(s.add_audio_root(&a_sub).is_err());
        assert_eq!((s.roots.len(), s.audio_roots.len()), (2, 1));
        assert!(s.remove_audio_root(&audio) && s.audio_roots.is_empty());

        assert!(s.remove_root(&b.canonicalize().unwrap()));
        assert!(!s.remove_root(&b));
        assert_eq!(s.roots.len(), 1);
    }

    #[test]
    fn save_load_roundtrip_and_corrupt_file() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());

        let s = Settings { roots: vec![PathBuf::from("/books")], audio_roots: vec![PathBuf::from("/audio")], reader: Some(serde_json::json!({ "theme": "sepia" })), ui: None, watch_folders: Some(false), auto_backup: None, music_folder: None, online_metadata: Some(true), online_comics: Some(true), online_dictionaries: Some(true), online_voices: Some(true), free_sources: [Source::Librivox].into(), online_catalogs: Some(true), catalogs: vec![crate::opds::Catalog { id: "1".into(), name: "Home".into(), url: "https://nas.example/opds".into(), user: Some("ana".into()), password: Some("pw".into()) }], ambience: Some(serde_json::json!({ "master": 0.5 })), online_manga: Some(true), online_authors: Some(true), download_folders: [(crate::folders::Service::Catalog, PathBuf::from("/books/Catalogs"))].into(), check_updates: Some(true), biblion_folder: None };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&path).unwrap().permissions()) & 0o777, 0o600);
        s.save(&path).unwrap(); // again, over the old one
        assert_eq!(Settings::load(&path), s);

        fs::write(&path, b"{ not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(tmp.path().join("settings.json.corrupt").exists());
    }
}
