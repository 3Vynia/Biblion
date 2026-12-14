//! Thin `#[tauri::command]` wrappers around `biblion_core::Library`.
//!
//! Every command is `async` and runs the (blocking) SQLite work on Tauri's
//! blocking pool: synchronous commands would run on the main thread and
//! freeze the window.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use biblion_core::dictionary::{Definition, DictionaryInfo};
use biblion_core::backup::RestoreReport;
use biblion_core::spelling::Correction;
use biblion_core::stats::ReadingStats;
use biblion_core::health::{DuplicateGroup, DuplicateKind, HealthBook, HealthCounts, ProblemKind};
use biblion_core::scanner::{ScanEvent, ScanOptions, ScanReport};
use biblion_core::{
    Annotation, AnnotationEntry, AnnotationQuery, AudioBook, AuthorEntry, Book, BookId, BookQuery, BookStats, Format, BookSummary,
    Library, LibraryStats, Metadata, NewAnnotation, Page, Shelf, TagEntry,
};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;

use crate::settings::Settings;
use crate::backup::{self, AutoBackup, BackupSummary};
use crate::free::{self, FreeDetails, FreeError, FreePage, FreeSources, Source};
use crate::freedict;
use crate::voice;
use crate::wiktionary;
use crate::music::{self, MusicLibrary};
use crate::online::{Details, NetError, SourceResults, Sources};
use crate::watcher::FolderWatcher;

/// Upper bound for one listing page (the grid asks for 200).
const MAX_PAGE: u32 = 1000;
/// Minimum interval between progress events sent to the UI.
const EVENT_INTERVAL: Duration = Duration::from_millis(100);

pub struct AppState {
    pub lib: Arc<Library>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub watcher: FolderWatcher,
    /// Start of every audio address (see `media.rs`).
    pub media: String,
    /// Tracks of the music folder's last listing.
    pub music: Mutex<Vec<PathBuf>>,
    pub online: Arc<Sources>,
    pub free: Arc<FreeSources>,
    /// Downloads under way, to stop them.
    pub downloads: Arc<Mutex<HashMap<(Source, String), Arc<AtomicBool>>>>,
    pub freedict: Arc<freedict::Client>,
    pub wiktionary: Arc<wiktionary::Client>,
    /// The dictionary being downloaded, one at a time, to stop it.
    pub dictionary_download: Mutex<Option<Arc<AtomicBool>>>,
    /// Set while details are being written into files; stops it.
    pub embedding: Mutex<Option<Arc<AtomicBool>>>,
    /// Reads aloud, in a process of its own.
    pub voice: Arc<biblion_voice::Voice>,
    /// Set while its files are downloaded; stops it.
    pub voice_download: Mutex<Option<Arc<AtomicBool>>>,
}

impl AppState {
    fn voice_dir(&self) -> PathBuf {
        voice::dir(self.settings_path.parent().unwrap_or(&self.settings_path))
    }

    /// The file behind an audio address: `music/<track>` or
    /// `book/<id>/<file>`.
    pub fn media_file(&self, name: &str) -> Option<PathBuf> {
        match name.split_once('/')? {
            ("music", n) => self.music.lock().unwrap().get(n.parse::<usize>().ok()?).cloned(),
            ("book", rest) => {
                let (id, n) = rest.split_once('/')?;
                let files = self.lib.audio_files(id.parse().ok()?).ok()?;
                files.into_iter().nth(n.parse().ok()?)
            }
            _ => None,
        }
    }
}

/// Error sent to the UI: a stable `code` to branch on plus a readable message.
#[derive(Debug, Serialize)]
pub struct CmdError {
    pub code: &'static str,
    pub message: String,
}

impl CmdError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

impl From<biblion_core::Error> for CmdError {
    fn from(e: biblion_core::Error) -> Self {
        use biblion_core::Error as E;
        let code = match &e {
            E::Cancelled => "cancelled",
            E::AlreadyExists(_) => "exists",
            E::NotFound(_) => "not_found",
            E::Db(_) => "database",
            E::Io { .. } => "io",
            E::Corrupt { .. } | E::Image(_) | E::UnsupportedFormat(_) => "invalid_file",
        };
        Self::new(code, e.to_string())
    }
}

type CmdResult<T> = Result<T, CmdError>;

async fn blocking<T, F>(f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> biblion_core::Result<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
        .map_err(CmdError::from)
}

// ── Library folders ─────────────────────────────────────────────────────

#[tauri::command]
pub fn get_roots(state: State<'_, AppState>) -> Vec<PathBuf> {
    state.settings.lock().unwrap().roots.clone()
}

fn update_settings<T>(state: &AppState, f: impl FnOnce(&mut Settings) -> Result<T, String>) -> CmdResult<Vec<PathBuf>> {
    let mut settings = state.settings.lock().unwrap();
    let mut next = settings.clone();
    f(&mut next).map_err(|m| CmdError::new("invalid_folder", m))?;
    next.save(&state.settings_path).map_err(|e| CmdError::new("io", format!("cannot save settings: {e}")))?;
    *settings = next;
    state.watcher.set_roots(settings.watched_roots());
    Ok(settings.roots.clone())
}

#[tauri::command]
pub fn get_watch_folders(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().watching()
}

#[tauri::command]
pub fn set_watch_folders(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.watch_folders = Some(on);
        Ok(())
    })?;
    Ok(())
}

#[tauri::command]
pub fn add_root(state: State<'_, AppState>, path: PathBuf) -> CmdResult<Vec<PathBuf>> {
    update_settings(&state, |s| s.add_root(&path))
}

#[tauri::command]
pub fn remove_root(state: State<'_, AppState>, path: PathBuf) -> CmdResult<Vec<PathBuf>> {
    update_settings(&state, |s| {
        s.remove_root(&path);
        Ok(())
    })
}

#[tauri::command]
pub fn get_audio_roots(state: State<'_, AppState>) -> Vec<PathBuf> {
    state.settings.lock().unwrap().audio_roots.clone()
}

#[tauri::command]
pub fn add_audio_root(state: State<'_, AppState>, path: PathBuf) -> CmdResult<Vec<PathBuf>> {
    update_settings(&state, |s| s.add_audio_root(&path))?;
    Ok(get_audio_roots(state))
}

#[tauri::command]
pub fn remove_audio_root(state: State<'_, AppState>, path: PathBuf) -> CmdResult<Vec<PathBuf>> {
    update_settings(&state, |s| {
        s.remove_audio_root(&path);
        Ok(())
    })?;
    Ok(get_audio_roots(state))
}

#[tauri::command]
pub fn get_reader_settings(state: State<'_, AppState>) -> Option<serde_json::Value> {
    state.settings.lock().unwrap().reader.clone()
}

#[tauri::command]
pub fn set_reader_settings(state: State<'_, AppState>, value: serde_json::Value) -> CmdResult<()> {
    if !value.is_object() {
        return Err(CmdError::new("invalid_argument", "reader settings must be an object"));
    }
    update_settings(&state, |s| {
        s.reader = Some(value);
        Ok(())
    })
    .map(|_| ())
}

#[tauri::command]
pub fn get_ui_settings(state: State<'_, AppState>) -> Option<serde_json::Value> {
    state.settings.lock().unwrap().ui.clone()
}

#[tauri::command]
pub fn set_ui_settings(state: State<'_, AppState>, value: serde_json::Value) -> CmdResult<()> {
    if !value.is_object() {
        return Err(CmdError::new("invalid_argument", "interface settings must be an object"));
    }
    update_settings(&state, |s| {
        s.ui = Some(value);
        Ok(())
    })
    .map(|_| ())
}

#[tauri::command]
pub fn get_ambience_settings(state: State<'_, AppState>) -> Option<serde_json::Value> {
    state.settings.lock().unwrap().ambience.clone()
}

#[tauri::command]
pub fn set_ambience_settings(state: State<'_, AppState>, value: serde_json::Value) -> CmdResult<()> {
    if !value.is_object() {
        return Err(CmdError::new("invalid_argument", "ambience settings must be an object"));
    }
    update_settings(&state, |s| {
        s.ambience = Some(value);
        Ok(())
    })
    .map(|_| ())
}

/// Where the library lives (shown in Settings).
#[tauri::command]
pub fn data_dir(state: State<'_, AppState>) -> PathBuf {
    state.settings_path.parent().map(PathBuf::from).unwrap_or_default()
}

// ── Scanning ─────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn scan(state: State<'_, AppState>, force: bool, on_event: Channel<ScanEvent>) -> CmdResult<ScanReport> {
    let (roots, audio_roots) = {
        let s = state.settings.lock().unwrap();
        (s.roots.clone(), s.audio_roots.clone())
    };
    if roots.is_empty() && audio_roots.is_empty() {
        return Err(CmdError::new("no_folders", "Add a library folder before scanning"));
    }
    let lib = state.lib.clone();
    blocking(move || {
        let last = Mutex::new(Instant::now() - EVENT_INTERVAL);
        let on_event = move |ev: ScanEvent| {
            let send = match ev {
                ScanEvent::Finished { .. } => true,
                _ => {
                    let mut last = last.lock().unwrap();
                    let due = last.elapsed() >= EVENT_INTERVAL;
                    if due {
                        *last = Instant::now();
                    }
                    due
                }
            };
            if send {
                let _ = on_event.send(ev);
            }
        };
        let report = lib.scan(&ScanOptions { roots, audio_roots, force, ..Default::default() }, &on_event)?;
        tracing::info!(
            found = report.found,
            added = report.added,
            updated = report.updated,
            unchanged = report.unchanged,
            missing = report.missing,
            errors = report.errors,
            elapsed_ms = report.elapsed_ms as u64,
            "scan finished"
        );
        Ok(report)
    })
    .await
}

#[tauri::command]
pub fn cancel_scan(state: State<'_, AppState>) {
    state.lib.cancel_scan();
}

#[tauri::command]
pub fn is_scanning(state: State<'_, AppState>) -> bool {
    state.lib.is_scanning()
}

// ── Queries ──────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn list_books(state: State<'_, AppState>, mut query: BookQuery) -> CmdResult<Page<BookSummary>> {
    query.limit = query.limit.clamp(1, MAX_PAGE);
    let lib = state.lib.clone();
    blocking(move || lib.list_books(&query)).await
}

/// For a search that found little: the likely intended words, if any.
#[tauri::command]
pub async fn correct_search(state: State<'_, AppState>, text: String) -> CmdResult<Option<Correction>> {
    let lib = state.lib.clone();
    blocking(move || lib.correct_search(&text)).await
}

#[tauri::command]
pub async fn get_book(state: State<'_, AppState>, id: BookId) -> CmdResult<Book> {
    let lib = state.lib.clone();
    blocking(move || lib.get_book(id)).await
}

#[tauri::command]
pub async fn stats(state: State<'_, AppState>) -> CmdResult<LibraryStats> {
    let lib = state.lib.clone();
    blocking(move || lib.stats()).await
}

#[tauri::command]
pub async fn list_authors(
    state: State<'_, AppState>,
    prefix: Option<String>,
    offset: u32,
    limit: u32,
) -> CmdResult<Page<AuthorEntry>> {
    let lib = state.lib.clone();
    let limit = limit.clamp(1, MAX_PAGE);
    blocking(move || lib.list_authors(prefix.as_deref().filter(|p| !p.trim().is_empty()), offset, limit)).await
}

#[tauri::command]
pub async fn list_series(state: State<'_, AppState>, offset: u32, limit: u32) -> CmdResult<Page<(String, u64)>> {
    let lib = state.lib.clone();
    let limit = limit.clamp(1, MAX_PAGE);
    blocking(move || lib.list_series(offset, limit)).await
}

#[tauri::command]
pub async fn analyze_book(state: State<'_, AppState>, id: BookId) -> CmdResult<BookStats> {
    let lib = state.lib.clone();
    blocking(move || lib.analyze(id)).await
}

// ── Collections ──────────────────────────────────────────────────────────

#[tauri::command]
pub async fn set_favorite(state: State<'_, AppState>, id: BookId, favorite: bool) -> CmdResult<()> {
    let lib = state.lib.clone();
    blocking(move || lib.set_favorite(id, favorite)).await
}

#[tauri::command]
pub async fn list_shelves(state: State<'_, AppState>) -> CmdResult<Vec<Shelf>> {
    let lib = state.lib.clone();
    blocking(move || lib.list_shelves()).await
}

fn collection_name(name: &str) -> CmdResult<String> {
    let name = name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(CmdError::new("invalid_argument", "Collection names must have 1 to 80 characters"));
    }
    Ok(name)
}

fn unique_name_error(e: CmdError) -> CmdError {
    if e.message.contains("UNIQUE") {
        CmdError::new("already_exists", "A collection with that name already exists")
    } else {
        e
    }
}

#[tauri::command]
pub async fn create_shelf(state: State<'_, AppState>, name: String) -> CmdResult<i64> {
    let name = collection_name(&name)?;
    let lib = state.lib.clone();
    blocking(move || lib.create_shelf(&name)).await.map_err(unique_name_error)
}

#[tauri::command]
pub async fn rename_shelf(state: State<'_, AppState>, id: i64, name: String) -> CmdResult<()> {
    let name = collection_name(&name)?;
    let lib = state.lib.clone();
    blocking(move || lib.rename_shelf(id, &name)).await.map_err(unique_name_error)
}

#[tauri::command]
pub async fn delete_shelf(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    let lib = state.lib.clone();
    blocking(move || lib.delete_shelf(id)).await
}

#[tauri::command]
pub async fn list_tags(
    state: State<'_, AppState>,
    prefix: Option<String>,
    offset: u32,
    limit: u32,
) -> CmdResult<Page<TagEntry>> {
    let lib = state.lib.clone();
    let limit = limit.clamp(1, MAX_PAGE);
    blocking(move || lib.list_tags(prefix.as_deref().filter(|p| !p.trim().is_empty()), offset, limit)).await
}

#[tauri::command]
pub async fn list_languages(state: State<'_, AppState>) -> CmdResult<Vec<(String, u64)>> {
    let lib = state.lib.clone();
    blocking(move || lib.list_languages()).await
}

#[tauri::command]
pub async fn set_in_shelf(state: State<'_, AppState>, shelf: i64, book: BookId, member: bool) -> CmdResult<()> {
    let lib = state.lib.clone();
    blocking(move || if member { lib.add_to_shelf(shelf, book) } else { lib.remove_from_shelf(shelf, book) }).await
}

/// Number of books per call; more than this is a bug in the UI.
const MAX_BATCH: usize = 100_000;

#[tauri::command]
pub async fn remove_from_shelf(state: State<'_, AppState>, shelf: i64, books: Vec<BookId>) -> CmdResult<usize> {
    if books.len() > MAX_BATCH {
        return Err(CmdError::new("invalid_argument", "too many books in one request"));
    }
    let lib = state.lib.clone();
    blocking(move || lib.remove_many_from_shelf(shelf, &books)).await
}

#[tauri::command]
pub async fn book_shelves(state: State<'_, AppState>, id: BookId) -> CmdResult<Vec<i64>> {
    let lib = state.lib.clone();
    blocking(move || lib.book_shelves(id)).await
}

// ── Highlights, notes and bookmarks ──────────────────────────────────────

#[tauri::command]
pub async fn add_annotation(state: State<'_, AppState>, annotation: NewAnnotation) -> CmdResult<i64> {
    let lib = state.lib.clone();
    blocking(move || lib.add_annotation(&annotation)).await
}

#[tauri::command]
pub async fn update_annotation(
    state: State<'_, AppState>,
    id: i64,
    note: Option<String>,
    color: Option<String>,
) -> CmdResult<()> {
    let lib = state.lib.clone();
    blocking(move || lib.update_annotation(id, note.as_deref(), color.as_deref())).await
}

#[tauri::command]
pub async fn delete_annotation(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    let lib = state.lib.clone();
    blocking(move || lib.delete_annotation(id)).await
}

#[tauri::command]
pub async fn book_annotations(state: State<'_, AppState>, id: BookId) -> CmdResult<Vec<Annotation>> {
    let lib = state.lib.clone();
    blocking(move || lib.book_annotations(id)).await
}

#[tauri::command]
pub async fn list_annotations(state: State<'_, AppState>, query: AnnotationQuery) -> CmdResult<Page<AnnotationEntry>> {
    let lib = state.lib.clone();
    blocking(move || lib.list_annotations(&query)).await
}

#[tauri::command]
pub async fn annotation_counts(state: State<'_, AppState>) -> CmdResult<(u64, u64)> {
    let lib = state.lib.clone();
    blocking(move || lib.annotation_counts()).await
}

// ── Comics ───────────────────────────────────────────────────────────────

/// Page names of a CBZ/CBR in reading order (images load via `comic://`).
#[tauri::command]
pub async fn comic_pages(state: State<'_, AppState>, id: BookId) -> CmdResult<Vec<String>> {
    let lib = state.lib.clone();
    blocking(move || lib.comic_pages(id)).await
}

// ── Covers ───────────────────────────────────────────────────────────────

/// Books of a format that still have no cover (for background generation).
#[tauri::command]
pub async fn books_without_cover(state: State<'_, AppState>, format: Format, limit: u32) -> CmdResult<Vec<BookId>> {
    let lib = state.lib.clone();
    blocking(move || lib.books_without_cover(format, limit.clamp(1, 500))).await
}

/// Stores a cover rendered by the UI (e.g. page 1 of a PDF). Returns its key.
#[tauri::command]
pub async fn set_cover(state: State<'_, AppState>, id: BookId, image: Vec<u8>) -> CmdResult<String> {
    if image.is_empty() || image.len() > 16 * 1024 * 1024 {
        return Err(CmdError::new("invalid_argument", "the cover image is empty or too large"));
    }
    let lib = state.lib.clone();
    blocking(move || lib.set_cover(id, &image)).await
}

/// Saves metadata edited by the user (or picked from Open Library). The book
/// is marked as edited, so rescans keep these values.
#[tauri::command]
pub async fn update_metadata(state: State<'_, AppState>, id: BookId, metadata: Metadata) -> CmdResult<()> {
    let lib = state.lib.clone();
    blocking(move || lib.update_metadata(id, metadata)).await
}

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp"];
const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;

/// Reads an image file the user picked, refusing anything that is not one.
fn read_image_file(path: &std::path::Path) -> CmdResult<Vec<u8>> {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    if !IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        return Err(CmdError::new("invalid_argument", "Choose a JPEG, PNG, WebP, GIF or BMP image"));
    }
    let meta = std::fs::metadata(path).map_err(|e| CmdError::new("io", format!("Cannot open {}: {e}", path.display())))?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err(CmdError::new("invalid_argument", "This image is too large (over 32 MB)"));
    }
    std::fs::read(path).map_err(|e| CmdError::new("io", format!("Cannot read {}: {e}", path.display())))
}

/// An image file's bytes, to preview it before it becomes a cover.
#[tauri::command]
pub async fn read_image(path: PathBuf) -> CmdResult<tauri::ipc::Response> {
    let bytes = tauri::async_runtime::spawn_blocking(move || read_image_file(&path))
        .await
        .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))??;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Makes an image file the book's cover (kept by rescans and backups).
#[tauri::command]
pub async fn cover_from_file(state: State<'_, AppState>, id: BookId, path: PathBuf) -> CmdResult<String> {
    let lib = state.lib.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = read_image_file(&path)?;
        lib.replace_cover(id, &bytes).map_err(CmdError::from)
    })
    .await
    .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
}

// ── Open Library ─────────────────────────────────────────────────────────

impl From<NetError> for CmdError {
    fn from(e: NetError) -> Self {
        let code = match &e {
            NetError::Offline(..) => "offline",
            e if e.not_found() => "not_found",
            NetError::Http(..) => "online_error",
            NetError::Invalid(..) => "invalid_argument",
        };
        Self::new(code, e.to_string())
    }
}

#[tauri::command]
pub fn get_online_metadata(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().online_metadata.unwrap_or(false)
}

#[tauri::command]
pub fn set_online_metadata(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.online_metadata = Some(on);
        Ok(())
    })?;
    Ok(())
}

#[tauri::command]
pub fn get_online_comics(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().online_comics.unwrap_or(false)
}

#[tauri::command]
pub fn set_online_comics(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.online_comics = Some(on);
        Ok(())
    })?;
    Ok(())
}

/// Runs a request on the blocking pool, only when the user allowed it.
async fn online<T, F>(state: &AppState, f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(&Sources) -> Result<T, CmdError> + Send + 'static,
{
    if !state.settings.lock().unwrap().online_metadata.unwrap_or(false) {
        return Err(CmdError::new("disabled", "Looking up books online is turned off in Settings"));
    }
    let sources = state.online.clone();
    tauri::async_runtime::spawn_blocking(move || f(&sources))
        .await
        .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
}

/// Searches every source at once; the Grand Comics Database, only for comics
/// and when it is allowed.
#[tauri::command]
pub async fn md_search(state: State<'_, AppState>, title: String, author: String, isbn: String, comic: bool) -> CmdResult<Vec<SourceResults>> {
    let comics = comic && get_online_comics(state.clone());
    online(&state, move |s| Ok(s.search(&title, &author, &isbn, comics))).await
}

#[tauri::command]
pub async fn md_details(state: State<'_, AppState>, source: String, key: String, number: Option<String>) -> CmdResult<Details> {
    if source == "gcd" && !get_online_comics(state.clone()) {
        return Err(CmdError::new("disabled", "Looking up books online is turned off in Settings"));
    }
    online(&state, move |s| Ok(s.details(&source, &key, number.as_deref())?)).await
}

/// A cover preview, sent as raw bytes.
#[tauri::command]
pub async fn md_cover(state: State<'_, AppState>, token: String) -> CmdResult<tauri::ipc::Response> {
    let bytes = online(&state, move |s| Ok(s.cover(&token, false)?)).await?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Downloads the large cover and makes it the book's cover.
#[tauri::command]
pub async fn md_apply_cover(state: State<'_, AppState>, id: BookId, token: String) -> CmdResult<String> {
    let lib = state.lib.clone();
    online(&state, move |s| {
        let bytes = s.cover(&token, true)?;
        Ok(lib.replace_cover(id, &bytes)?)
    })
    .await
}

// ── Music ────────────────────────────────────────────────────────────────

async fn list_music(state: &AppState, folder: Option<PathBuf>) -> CmdResult<MusicLibrary> {
    let Some(folder) = folder else {
        state.music.lock().unwrap().clear();
        return Ok(MusicLibrary::default());
    };
    let media = state.media.clone();
    let (files, lib) = tauri::async_runtime::spawn_blocking(move || {
        let files = music::list(&folder);
        let lib = music::describe(&folder, &files, &media);
        (files, lib)
    })
    .await
    .map_err(|e| CmdError::new("internal", e.to_string()))?;
    *state.music.lock().unwrap() = files;
    Ok(lib)
}

/// An audiobook's chapters, and where to play each of its files from.
#[derive(Serialize)]
pub struct AudioBookInfo {
    #[serde(flatten)]
    book: AudioBook,
    urls: Vec<String>,
}

#[tauri::command]
pub async fn audio_book(state: State<'_, AppState>, id: BookId) -> CmdResult<AudioBookInfo> {
    let (lib, media) = (state.lib.clone(), state.media.clone());
    blocking(move || {
        let book = lib.audio_book(id)?;
        let urls = (0..book.files).map(|n| format!("{media}/book/{id}/{n}")).collect();
        Ok(AudioBookInfo { book, urls })
    })
    .await
}

/// Lists the music folder (again: files may have changed since).
#[tauri::command]
pub async fn get_music(state: State<'_, AppState>) -> CmdResult<MusicLibrary> {
    let folder = state.settings.lock().unwrap().music_folder.clone();
    list_music(state.inner(), folder).await
}

/// Sets (or, with no path, forgets) the music folder and lists it.
#[tauri::command]
pub async fn set_music_folder(state: State<'_, AppState>, path: Option<PathBuf>) -> CmdResult<MusicLibrary> {
    let folder = match path {
        Some(p) => {
            let p = p.canonicalize().map_err(|e| CmdError::new("invalid_folder", format!("Cannot open {}: {e}", p.display())))?;
            if !p.is_dir() {
                return Err(CmdError::new("invalid_folder", format!("{} is not a folder", p.display())));
            }
            Some(p)
        }
        None => None,
    };
    let chosen = folder.clone();
    update_settings(&state, move |s| {
        s.music_folder = chosen;
        Ok(())
    })?;
    list_music(state.inner(), folder).await
}

// ── Backups ──────────────────────────────────────────────────────────────

fn data_folder(state: &AppState) -> PathBuf {
    state.settings_path.parent().map(PathBuf::from).unwrap_or_default()
}

/// Saves a backup of progress, notes, collections, reading time and
/// preferences to `path`.
#[tauri::command]
pub async fn export_backup(state: State<'_, AppState>, path: PathBuf) -> CmdResult<BackupSummary> {
    let lib = state.lib.clone();
    let settings = state.settings.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let file = backup::build(&lib, &settings)?;
        backup::write(&file, &path).map_err(|e| CmdError::new("io", format!("Cannot save the backup: {e}")))
    })
    .await
    .map_err(|e| CmdError::new("internal", e.to_string()))?
}

#[derive(Debug, Serialize)]
pub struct BackupPreview {
    pub created_at: i64,
    pub app_version: String,
    pub has_settings: bool,
    /// What restoring would change (nothing is changed yet).
    pub report: RestoreReport,
}

#[tauri::command]
pub async fn inspect_backup(state: State<'_, AppState>, path: PathBuf) -> CmdResult<BackupPreview> {
    let lib = state.lib.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let file = backup::read(&path).map_err(|m| CmdError::new("invalid_backup", m))?;
        let report = lib.restore_backup(&file.library, true)?;
        let s = &file.settings;
        Ok(BackupPreview {
            created_at: file.created_at,
            app_version: file.app_version,
            has_settings: s.reader.is_some() || s.ui.is_some() || s.ambience.is_some(),
            report,
        })
    })
    .await
    .map_err(|e| CmdError::new("internal", e.to_string()))?
}

/// Merges a backup into the library; with `settings`, its preferences
/// replace the current ones too.
#[tauri::command]
pub async fn restore_backup(state: State<'_, AppState>, path: PathBuf, settings: bool) -> CmdResult<RestoreReport> {
    let lib = state.lib.clone();
    let file = tauri::async_runtime::spawn_blocking(move || backup::read(&path))
        .await
        .map_err(|e| CmdError::new("internal", e.to_string()))?
        .map_err(|m| CmdError::new("invalid_backup", m))?;
    let library = file.library.clone();
    let report = blocking(move || lib.restore_backup(&library, false)).await?;
    if settings {
        update_settings(&state, |s| {
            let b = &file.settings;
            if b.reader.is_some() {
                s.reader = b.reader.clone();
            }
            if b.ui.is_some() {
                s.ui = b.ui.clone();
            }
            if b.ambience.is_some() {
                s.ambience = b.ambience.clone();
            }
            Ok(())
        })?;
    }
    tracing::info!(annotations = report.annotations, progress = report.progress, "backup restored");
    Ok(report)
}

#[tauri::command]
pub fn list_auto_backups(state: State<'_, AppState>) -> Vec<AutoBackup> {
    backup::list_auto(&data_folder(&state))
}

#[tauri::command]
pub fn backups_dir(state: State<'_, AppState>) -> PathBuf {
    backup::auto_dir(&data_folder(&state))
}

#[tauri::command]
pub fn get_auto_backup(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().auto_backup.unwrap_or(true)
}

#[tauri::command]
pub fn set_auto_backup(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.auto_backup = Some(on);
        Ok(())
    })?;
    Ok(())
}

/// Saves text the UI made (notes as Markdown) to a file the user chose.
#[tauri::command]
pub async fn save_text_file(path: PathBuf, contents: String) -> CmdResult<()> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "md" | "txt" | "csv") {
        return Err(CmdError::new("invalid_argument", "Only .md, .txt and .csv files can be written"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let tmp = path.with_extension(format!("{ext}.tmp"));
        std::fs::write(&tmp, contents).and_then(|_| std::fs::rename(&tmp, &path))
    })
    .await
    .map_err(|e| CmdError::new("internal", e.to_string()))?
    .map_err(|e| CmdError::new("io", format!("Cannot save the file: {e}")))
}

// ── Reading statistics ───────────────────────────────────────────────────

/// Adds reading time and page turns to a book's local day (`YYYY-MM-DD`).
#[tauri::command]
pub async fn log_reading(state: State<'_, AppState>, id: BookId, day: String, seconds: u32, pages: u32) -> CmdResult<()> {
    let lib = state.lib.clone();
    blocking(move || lib.log_reading(id, &day, seconds, pages)).await
}

#[tauri::command]
pub async fn reading_stats(
    state: State<'_, AppState>,
    from: String,
    to: String,
    finished_from: i64,
    finished_to: i64,
) -> CmdResult<ReadingStats> {
    let lib = state.lib.clone();
    blocking(move || lib.reading_stats(&from, &to, finished_from, finished_to)).await
}

// ── Library health ───────────────────────────────────────────────────────

#[tauri::command]
pub async fn duplicates(state: State<'_, AppState>, kind: DuplicateKind) -> CmdResult<Vec<DuplicateGroup>> {
    let lib = state.lib.clone();
    blocking(move || lib.duplicates(kind)).await
}

#[tauri::command]
pub async fn health_counts(state: State<'_, AppState>) -> CmdResult<HealthCounts> {
    let lib = state.lib.clone();
    blocking(move || lib.health_counts()).await
}

#[tauri::command]
pub async fn problem_books(state: State<'_, AppState>, kind: ProblemKind, offset: u32, limit: u32) -> CmdResult<Page<HealthBook>> {
    let lib = state.lib.clone();
    blocking(move || lib.problem_books(kind, offset, limit.clamp(1, MAX_PAGE))).await
}

/// Takes books out of the library; their files stay where they are.
#[tauri::command]
pub async fn forget_books(state: State<'_, AppState>, ids: Vec<BookId>) -> CmdResult<usize> {
    let lib = state.lib.clone();
    blocking(move || lib.remove_books(&ids)).await
}

#[derive(Debug, Serialize)]
pub struct TrashReport {
    pub removed: usize,
    /// (path, reason) of files that could not be moved.
    pub failed: Vec<(String, String)>,
}

/// Moves the books' files to the system trash (so they can be restored)
/// and takes the books out of the library.
#[tauri::command]
pub async fn trash_books(state: State<'_, AppState>, ids: Vec<BookId>) -> CmdResult<TrashReport> {
    let lib = state.lib.clone();
    blocking(move || {
        let mut gone = Vec::new();
        let mut failed = Vec::new();
        for id in ids {
            let book = lib.get_book(id)?;
            let path = PathBuf::from(&book.path);
            if !path.exists() {
                gone.push(id);
                continue;
            }
            match trash::delete(&path) {
                Ok(()) => gone.push(id),
                Err(e) => failed.push((book.path, e.to_string())),
            }
        }
        let removed = lib.remove_books(&gone)?;
        tracing::info!(removed, failed = failed.len(), "moved books to the trash");
        Ok(TrashReport { removed, failed })
    })
    .await
}

/// Forgets every book whose file is gone.
#[tauri::command]
pub async fn forget_missing(state: State<'_, AppState>) -> CmdResult<usize> {
    let lib = state.lib.clone();
    blocking(move || lib.remove_books(&lib.problem_ids(ProblemKind::Missing)?)).await
}

/// Reads these books' files again (after a download finished, say). With
/// no ids, every book that could not be read.
#[tauri::command]
pub async fn reread_books(state: State<'_, AppState>, ids: Option<Vec<BookId>>) -> CmdResult<ScanReport> {
    let lib = state.lib.clone();
    blocking(move || {
        let ids = match ids {
            Some(ids) => ids,
            None => lib.problem_ids(ProblemKind::Unreadable)?,
        };
        let mut opts = ScanOptions { force: true, light: true, ..Default::default() };
        for id in ids {
            let book = lib.get_book(id)?;
            let roots = if book.format == Format::Audio { &mut opts.audio_roots } else { &mut opts.roots };
            roots.push(PathBuf::from(book.path));
        }
        lib.scan(&opts, &|_| {})
    })
    .await
}

// ── Dictionaries ─────────────────────────────────────────────────────────

#[tauri::command]
pub async fn list_dictionaries(state: State<'_, AppState>) -> CmdResult<Vec<DictionaryInfo>> {
    let lib = state.lib.clone();
    blocking(move || Ok(lib.list_dictionaries())).await
}

#[tauri::command]
pub async fn define(state: State<'_, AppState>, word: String) -> CmdResult<Vec<Definition>> {
    let word: String = word.trim().chars().take(100).collect();
    if word.is_empty() {
        return Ok(Vec::new());
    }
    let lib = state.lib.clone();
    blocking(move || Ok(lib.define(&word))).await
}

#[tauri::command]
pub async fn install_dictionary(state: State<'_, AppState>, path: PathBuf) -> CmdResult<Vec<DictionaryInfo>> {
    let lib = state.lib.clone();
    blocking(move || lib.install_dictionary(&path)).await
}

#[tauri::command]
pub async fn remove_dictionary(state: State<'_, AppState>, id: String) -> CmdResult<Vec<DictionaryInfo>> {
    let lib = state.lib.clone();
    blocking(move || lib.remove_dictionary(&id)).await
}

// ── Details inside the files ─────────────────────────────────────────────

#[derive(Serialize, Default)]
pub struct EmbedReport {
    written: usize,
    copied: usize,
    /// CBZ files that took the place of the originals.
    converted: usize,
    /// Books that could not be written, and why.
    failed: Vec<(String, String)>,
    cancelled: bool,
}

#[tauri::command]
pub async fn embed_plan(state: State<'_, AppState>, ids: Vec<BookId>) -> CmdResult<biblion_core::library::EmbedPlan> {
    let lib = state.lib.clone();
    blocking(move || lib.embed_plan(&ids)).await
}

/// Writes the details of these comics inside their files, one by one.
#[tauri::command]
pub async fn embed_details(state: State<'_, AppState>, ids: Vec<BookId>, replace: bool, on_progress: Channel<usize>) -> CmdResult<EmbedReport> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = state.embedding.lock().unwrap();
        if running.is_some() {
            return Err(CmdError::new("busy", "Other files are being written"));
        }
        *running = Some(cancel.clone());
    }
    let lib = state.lib.clone();
    let result = blocking(move || {
        let mut report = EmbedReport::default();
        let mut folders = std::collections::BTreeSet::new();
        for (i, id) in ids.into_iter().enumerate() {
            let _ = on_progress.send(i);
            match lib.embed_details(id, replace, &cancel) {
                Ok(None) => continue,
                Ok(Some(done)) => {
                    let count = match done.copied {
                        true if replace => &mut report.converted,
                        true => &mut report.copied,
                        false => &mut report.written,
                    };
                    *count += 1;
                }
                Err(biblion_core::Error::Cancelled) => {
                    report.cancelled = true;
                    break;
                }
                Err(e) => {
                    let title = lib.get_book(id).ok().and_then(|b| b.metadata.title).unwrap_or_default();
                    report.failed.push((title, e.to_string()));
                    continue;
                }
            }
            if let Some(dir) = lib.get_book(id).ok().and_then(|b| PathBuf::from(b.path).parent().map(|p| p.to_owned())) {
                folders.insert(dir);
            }
        }
        // The copies are new books. When folders are watched, the watcher may
        // get there first, and that is fine.
        if !folders.is_empty() {
            if let Err(e) = lib.scan(&ScanOptions { roots: folders.into_iter().collect(), light: true, ..Default::default() }, &|_| {}) {
                tracing::info!("the new files will be found later: {e}");
            }
        }
        Ok(report)
    })
    .await;
    *state.embedding.lock().unwrap() = None;
    result
}

#[tauri::command]
pub fn cancel_embed(state: State<'_, AppState>) {
    if let Some(cancel) = &*state.embedding.lock().unwrap() {
        cancel.store(true, Ordering::Relaxed);
    }
}

// ── Dictionaries to download ─────────────────────────────────────────────

#[tauri::command]
pub fn get_online_dictionaries(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().online_dictionaries.unwrap_or(false)
}

#[tauri::command]
pub fn set_online_dictionaries(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.online_dictionaries = Some(on);
        Ok(())
    })?;
    Ok(())
}

/// Runs a request on the blocking pool, only when the user allowed it.
async fn dictionaries<T, F>(state: &AppState, f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(&freedict::Client, &wiktionary::Client) -> Result<T, CmdError> + Send + 'static,
{
    if !state.settings.lock().unwrap().online_dictionaries.unwrap_or(false) {
        return Err(CmdError::new("disabled", "Downloading dictionaries is turned off in Settings"));
    }
    let (free, wikt) = (state.freedict.clone(), state.wiktionary.clone());
    tauri::async_runtime::spawn_blocking(move || f(&free, &wikt))
        .await
        .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
}

/// What can be downloaded. One source failing does not hide the other.
#[derive(Default, serde::Serialize)]
pub struct DictionaryOffers {
    offers: Vec<freedict::Offer>,
    failed: Option<String>,
}

#[tauri::command]
pub async fn dictionary_offers(state: State<'_, AppState>) -> CmdResult<DictionaryOffers> {
    dictionaries(&state, |free, wikt| {
        let (a, b) = std::thread::scope(|s| {
            let a = s.spawn(|| free.offers());
            let b = wikt.offers();
            (a.join().unwrap_or_else(|_| Err(NetError::Invalid(freedict::NAME, "the request stopped".into()))), b)
        });
        match (a, b) {
            (Err(e), Err(_)) => Err(e.into()),
            (a, b) => {
                let mut all = DictionaryOffers::default();
                for r in [b, a] {
                    match r {
                        Ok(offers) => all.offers.extend(offers),
                        Err(e) => all.failed = Some(e.to_string()),
                    }
                }
                Ok(all)
            }
        }
    })
    .await
}

/// Downloads and installs a dictionary. An older edition of the same one is
/// removed once the new one is in place.
#[tauri::command]
pub async fn download_dictionary(state: State<'_, AppState>, id: String, on_progress: Channel<u64>) -> CmdResult<Vec<DictionaryInfo>> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = state.dictionary_download.lock().unwrap();
        if running.is_some() {
            return Err(CmdError::new("busy", "Another dictionary is being downloaded"));
        }
        *running = Some(cancel.clone());
    }
    let lib = state.lib.clone();
    let result = dictionaries(&state, move |free, wikt| {
        // Next to the dictionaries: same disk, and cleaned up every time.
        let dir = lib.dictionaries_dir().join(".download");
        let run = || {
            std::fs::create_dir_all(&dir).map_err(FreeError::from)?;
            let last = Mutex::new(Instant::now());
            let progress = |done| {
                let mut last = last.lock().unwrap();
                if last.elapsed() >= EVENT_INTERVAL {
                    *last = Instant::now();
                    let _ = on_progress.send(done);
                }
            };
            let (file, prefix) = if id.starts_with("wiktionary-") { wikt.download(&id, &dir, &cancel, &progress) } else { free.download(&id, &dir, &cancel, &progress) }?;
            let older: Vec<_> = lib.list_dictionaries().into_iter().filter(|d| d.id.starts_with(&prefix)).collect();
            let mut installed = lib.install_dictionary(&file)?;
            for d in older {
                installed = lib.remove_dictionary(&d.id)?;
            }
            Ok(installed)
        };
        let result = run();
        let _ = std::fs::remove_dir_all(&dir);
        result
    })
    .await;
    *state.dictionary_download.lock().unwrap() = None;
    result
}

#[tauri::command]
pub fn cancel_dictionary(state: State<'_, AppState>) {
    if let Some(cancel) = &*state.dictionary_download.lock().unwrap() {
        cancel.store(true, Ordering::Relaxed);
    }
}

// ── Reading aloud ────────────────────────────────────────────────────────

impl From<biblion_voice::VoiceError> for CmdError {
    fn from(e: biblion_voice::VoiceError) -> Self {
        let code = if matches!(e, biblion_voice::VoiceError::Cancelled) { "cancelled" } else { "voice" };
        CmdError::new(code, e.to_string())
    }
}

#[tauri::command]
pub fn voice_status(state: State<'_, AppState>) -> voice::Status {
    voice::status(&state.voice_dir())
}

#[tauri::command]
pub fn get_online_voices(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().online_voices.unwrap_or(false)
}

/// Turning it off also stops a download.
#[tauri::command]
pub fn set_online_voices(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.online_voices = Some(on);
        Ok(())
    })?;
    if !on {
        cancel_voice_download(state);
    }
    Ok(())
}

/// Downloads the voices. One that was stopped goes on from where it was.
#[tauri::command]
pub async fn download_voice(state: State<'_, AppState>, on_progress: Channel<u64>) -> CmdResult<voice::Status> {
    if !state.settings.lock().unwrap().online_voices.unwrap_or(false) {
        return Err(CmdError::new("disabled", "Downloading voices is turned off in Settings"));
    }
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = state.voice_download.lock().unwrap();
        if running.is_some() {
            return Err(CmdError::new("busy", "The voices are already being downloaded"));
        }
        *running = Some(cancel.clone());
    }
    let dir = state.voice_dir();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let last = Mutex::new(Instant::now());
        voice::download(&dir, &cancel, &|done| {
            let mut last = last.lock().unwrap();
            if last.elapsed() >= EVENT_INTERVAL {
                *last = Instant::now();
                let _ = on_progress.send(done);
            }
        })
        .map(|()| voice::status(&dir))
        .map_err(|e| match e {
            FreeError::Io(e) => CmdError::new("io", format!("Cannot save the voices: {e}")),
            e => e.into(),
        })
    })
    .await
    .unwrap_or_else(|e| Err(CmdError::new("internal", format!("background task failed: {e}"))));
    *state.voice_download.lock().unwrap() = None;
    result
}

#[tauri::command]
pub fn cancel_voice_download(state: State<'_, AppState>) {
    if let Some(cancel) = &*state.voice_download.lock().unwrap() {
        cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
pub fn remove_voice(state: State<'_, AppState>) -> CmdResult<voice::Status> {
    if state.voice_download.lock().unwrap().is_some() {
        return Err(CmdError::new("busy", "The voices are already being downloaded"));
    }
    state.voice.stop();
    let dir = state.voice_dir();
    voice::remove(&dir).map_err(|e| CmdError::new("io", format!("Cannot remove the voices: {e}")))?;
    Ok(voice::status(&dir))
}

/// The sound of one sentence: 16-bit samples, one channel.
#[tauri::command]
pub async fn voice_say(state: State<'_, AppState>, say: biblion_voice::Say) -> CmdResult<tauri::ipc::Response> {
    if say.text.chars().count() > biblion_voice::MAX_CHARS || !say.speed.is_finite() {
        return Err(CmdError::new("invalid_argument", "this is too long to say at once"));
    }
    let (voice, dir) = (state.voice.clone(), state.voice_dir());
    if !voice::status(&dir).installed {
        return Err(CmdError::new("no_voice", "The voices are not downloaded yet"));
    }
    let program = std::env::current_exe().map_err(|e| CmdError::new("voice", e.to_string()))?;
    let sound = tauri::async_runtime::spawn_blocking(move || voice.say(say, &program, &dir))
        .await
        .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))??;
    Ok(tauri::ipc::Response::new(sound))
}

#[tauri::command]
pub fn voice_cancel(state: State<'_, AppState>) {
    state.voice.cancel();
}

/// Nothing more to say for now: the memory is given back.
#[tauri::command]
pub fn voice_stop(state: State<'_, AppState>) {
    state.voice.stop();
}

// ── Reading ──────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn set_progress(
    state: State<'_, AppState>,
    id: BookId,
    locator: String,
    percent: f64,
    finished: bool,
) -> CmdResult<()> {
    if !percent.is_finite() {
        return Err(CmdError::new("invalid_argument", "progress must be a number"));
    }
    let lib = state.lib.clone();
    blocking(move || lib.set_progress(id, &locator, percent.clamp(0.0, 1.0), finished)).await
}

// ── Free books ───────────────────────────────────────────────────────────

impl From<FreeError> for CmdError {
    fn from(e: FreeError) -> Self {
        match e {
            FreeError::Net(e) => e.into(),
            FreeError::Io(e) => CmdError::new("io", format!("Cannot save the book: {e}")),
            FreeError::Cancelled => CmdError::new("cancelled", "Download cancelled"),
        }
    }
}

#[tauri::command]
pub fn get_free_sources(state: State<'_, AppState>) -> Vec<Source> {
    state.settings.lock().unwrap().free_sources.iter().copied().collect()
}

#[tauri::command]
pub fn set_free_source(state: State<'_, AppState>, source: Source, on: bool) -> CmdResult<Vec<Source>> {
    update_settings(&state, |s| {
        if on {
            s.free_sources.insert(source);
        } else {
            s.free_sources.remove(&source);
        }
        Ok(())
    })?;
    Ok(get_free_sources(state))
}

/// Runs a request on the blocking pool, only when the user allowed its source.
async fn free<T, F>(state: &AppState, source: Source, f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(&FreeSources) -> Result<T, CmdError> + Send + 'static,
{
    if !state.settings.lock().unwrap().free_sources.contains(&source) {
        return Err(CmdError::new("disabled", "This source is turned off in Settings"));
    }
    let sources = state.free.clone();
    tauri::async_runtime::spawn_blocking(move || f(&sources))
        .await
        .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
}

/// The library folder a source's books go to: the first of its kind.
fn free_root(state: &AppState, source: Source) -> Option<PathBuf> {
    let s = state.settings.lock().unwrap();
    if source == Source::Librivox { s.audio_roots.first() } else { s.roots.first() }.cloned()
}

#[tauri::command]
pub async fn free_search(state: State<'_, AppState>, source: Source, text: String, language: String, page: u32) -> CmdResult<FreePage> {
    free(&state, source, move |s| Ok(s.search(source, &text, &language, page.min(200))?)).await
}

#[tauri::command]
pub async fn free_details(state: State<'_, AppState>, source: Source, id: String) -> CmdResult<FreeDetails> {
    let (lib, root) = (state.lib.clone(), free_root(&state, source));
    free(&state, source, move |s| {
        let mut book = s.details(source, &id)?;
        if let Some(path) = root.map(|r| free::target(source, &r, &book)) {
            book.owned = if path.exists() { lib.book_at(&path)? } else { None };
            book.path = Some(path);
        }
        Ok(book)
    })
    .await
}

#[tauri::command]
pub async fn free_cover(state: State<'_, AppState>, source: Source, id: String) -> CmdResult<tauri::ipc::Response> {
    Ok(tauri::ipc::Response::new(free(&state, source, move |s| Ok(s.cover(source, &id)?)).await?))
}

/// Downloads a book into the library and answers with its id, or nothing when
/// another scan was running: that book shows up with the next one.
#[tauri::command]
pub async fn free_download(state: State<'_, AppState>, source: Source, id: String, on_progress: Channel<u64>) -> CmdResult<Option<BookId>> {
    let root = free_root(&state, source).ok_or_else(|| CmdError::new("no_folders", "Add a library folder for it in Settings first"))?;
    if !root.is_dir() {
        // An unplugged drive: do not make a folder where it should be.
        return Err(CmdError::new("io", format!("The folder {} is not available", root.display())));
    }
    let (lib, downloads, key) = (state.lib.clone(), state.downloads.clone(), (source, id));
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = downloads.lock().unwrap();
        if running.contains_key(&key) {
            return Err(CmdError::new("busy", "This book is already being downloaded"));
        }
        running.insert(key.clone(), cancel.clone());
    }
    let id = key.1.clone();
    let result = free(&state, source, move |s| {
        let book = s.details(source, &id)?;
        let path = free::target(source, &root, &book);
        let last = Mutex::new(Instant::now());
        s.download(source, &book, &path, &cancel, &|done| {
            let mut last = last.lock().unwrap();
            if last.elapsed() >= EVENT_INTERVAL {
                *last = Instant::now();
                let _ = on_progress.send(done);
            }
        })?;
        let folder = path.parent().map(PathBuf::from).into_iter().collect();
        let opts = match source {
            Source::Gutenberg => ScanOptions { roots: folder, light: true, ..Default::default() },
            Source::Librivox => ScanOptions { audio_roots: folder, light: true, ..Default::default() },
        };
        // The book is already saved: whatever happens here, a scan finds it.
        if let Err(e) = lib.scan(&opts, &|_| {}) {
            tracing::info!("downloaded book waits for the next scan: {e}");
        }
        Ok(lib.book_at(&path)?)
    })
    .await;
    downloads.lock().unwrap().remove(&key);
    result
}

#[tauri::command]
pub fn free_cancel(state: State<'_, AppState>, source: Source, id: String) {
    if let Some(cancel) = state.downloads.lock().unwrap().get(&(source, id)) {
        cancel.store(true, Ordering::Relaxed);
    }
}
