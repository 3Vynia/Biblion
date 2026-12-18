//! Where each download service keeps what it brings. Every service has a
//! folder of its own, chosen by the user (Biblion only suggests one), and
//! Biblion names what goes inside: author, then title.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    Gutenberg,
    Librivox,
    Catalog,
    Manga,
}

impl Service {
    pub const ALL: [Service; 4] = [Service::Gutenberg, Service::Librivox, Service::Catalog, Service::Manga];

    /// Audiobooks: their folder has to be one of the audiobook folders.
    pub fn audio(self) -> bool {
        self == Service::Librivox
    }

    /// The folder's name where Biblion 0.2 put them, inside the first library
    /// folder; also the name of the suggested one.
    pub fn folder_name(self) -> &'static str {
        match self {
            Service::Gutenberg => "Project Gutenberg",
            Service::Librivox => "LibriVox",
            Service::Catalog => "Catalogs",
            Service::Manga => "Manga",
        }
    }
}

impl Service {
    /// Its folder inside the Biblion folder.
    pub fn in_biblion(self) -> &'static str {
        match self {
            Service::Gutenberg | Service::Catalog => crate::location::BOOKS,
            Service::Librivox => crate::location::AUDIOBOOKS,
            Service::Manga => crate::location::MANGA,
        }
    }
}

/// Every service without a folder gets its own in the Biblion folder.
pub fn fill_defaults(s: &mut Settings, biblion: &Path, data_dir: &Path) {
    for service in Service::ALL {
        if !s.download_folders.contains_key(&service) {
            if let Err(e) = choose(s, service, &biblion.join(service.in_biblion()), data_dir) {
                tracing::warn!("no folder for {service:?}: {e}");
            }
        }
    }
}

/// A service's folder as the settings screen shows it.
#[derive(Debug, Clone, Serialize)]
pub struct FolderInfo {
    pub service: Service,
    pub folder: Option<PathBuf>,
    /// There and reachable (a drive can be unplugged).
    pub available: bool,
    /// What Biblion would choose: where earlier downloads already are, if
    /// any, so they are still known.
    pub suggested: PathBuf,
}

pub fn suggested(service: Service, s: &Settings, home: &Path) -> PathBuf {
    if let Some(b) = &s.biblion_folder {
        return b.join(service.in_biblion());
    }
    let first = if service.audio() { s.audio_roots.first() } else { s.roots.first() };
    match first {
        Some(root) => root.join(service.folder_name()),
        None => home.join("Biblion").join(service.folder_name()),
    }
}

pub fn info(s: &Settings, home: &Path) -> Vec<FolderInfo> {
    Service::ALL
        .iter()
        .map(|&service| {
            let folder = s.download_folders.get(&service).cloned();
            let available = folder.as_ref().is_some_and(|f| f.is_dir());
            FolderInfo { service, folder, available, suggested: suggested(service, s, home) }
        })
        .collect()
}

/// Makes `path` the service's folder: created if needed, and made part of the
/// library (of the audiobooks for LibriVox) when it is not yet, so what comes
/// is found by every scan.
pub fn choose(s: &mut Settings, service: Service, path: &Path, data_dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(path).map_err(|e| format!("Cannot make the folder {}: {e}", path.display()))?;
    let path = path.canonicalize().map_err(|e| format!("Cannot open folder {}: {e}", path.display()))?;
    if let Ok(data) = data_dir.canonicalize() {
        if path.starts_with(&data) || data.starts_with(&path) {
            return Err("Biblion keeps its own data there; choose another folder".into());
        }
    }
    let roots = if service.audio() { &s.audio_roots } else { &s.roots };
    if !roots.iter().any(|r| path.starts_with(r)) {
        if service.audio() { s.add_audio_root(&path)? } else { s.add_root(&path)? };
    }
    s.download_folders.insert(service, path.clone());
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_where_earlier_downloads_are() {
        let home = Path::new("/home/ana");
        let mut s = Settings::default();
        assert_eq!(suggested(Service::Gutenberg, &s, home), home.join("Biblion/Project Gutenberg"));
        s.roots = vec!["/books".into()];
        s.audio_roots = vec!["/audio".into()];
        assert_eq!(suggested(Service::Gutenberg, &s, home), Path::new("/books/Project Gutenberg"));
        assert_eq!(suggested(Service::Librivox, &s, home), Path::new("/audio/LibriVox"));
        assert_eq!(suggested(Service::Catalog, &s, home), Path::new("/books/Catalogs"));
    }

    #[test]
    fn a_chosen_folder_joins_the_library() {
        let tmp = tempfile::tempdir().unwrap();
        let (books, data) = (tmp.path().join("books"), tmp.path().join("data"));
        std::fs::create_dir_all(&books).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        let mut s = Settings::default();
        s.add_root(&books).unwrap();

        // Inside a library folder: nothing to add.
        let g = choose(&mut s, Service::Gutenberg, &books.join("Gutenberg"), &data).unwrap();
        assert!(g.is_dir());
        assert_eq!(s.roots.len(), 1);
        // Elsewhere: it becomes one, of audiobooks for LibriVox.
        let l = choose(&mut s, Service::Librivox, &tmp.path().join("listen"), &data).unwrap();
        assert_eq!(s.audio_roots, vec![l.clone()]);
        assert_eq!(s.download_folders.get(&Service::Librivox), Some(&l));
        // With a Biblion folder, the rest go inside it.
        let b = tmp.path().join("Biblion");
        s.biblion_folder = Some(b.clone());
        fill_defaults(&mut s, &b, &b.join("Data"));
        assert_eq!(s.download_folders.get(&Service::Manga), Some(&b.join("Manga").canonicalize().unwrap()));
        assert_eq!(s.download_folders.get(&Service::Catalog), Some(&b.join("Books").canonicalize().unwrap()));
        assert_eq!(s.download_folders.get(&Service::Librivox), Some(&l));
        // Never Biblion's own data.
        assert!(choose(&mut s, Service::Catalog, &data.join("x"), &data).is_err());
    }
}
