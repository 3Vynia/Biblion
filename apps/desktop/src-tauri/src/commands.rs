//! Thin `#[tauri::command]` wrappers around `biblion_core::Library`.
//!
//! Every command is `async` and runs the (blocking) SQLite work on Tauri's
//! blocking pool: synchronous commands would run on the main thread and
//! freeze the window.

use std::path::{Path, PathBuf};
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
    Annotation, AnnotationEntry, AnnotationQuery, AudioBook, AuthorEntry, Book, BookId, BookQuery, BookStats, BulkEdit, Format, BookSummary,
    Library, LibraryStats, Metadata, NewAnnotation, Page, Shelf, TagEntry,
};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;

use crate::settings::Settings;
use crate::backup::{self, AutoBackup, BackupSummary};
use crate::free::{self, FreeDetails, FreeError, FreePage, FreeSources, Source};
use crate::downloads::{Downloads, Item, Kind, Stop, Work};
use crate::files;
use crate::folders::{self, FolderInfo, Service};
use crate::location;
use crate::manga;
use crate::relocate;
use crate::freedict;
use crate::opds::{self, Catalog, CatalogInfo, Feed, Wanted};
use crate::voice;
use crate::suwayomi;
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
    /// The songs being played.
    pub songs: Arc<crate::sound::Songs>,
    pub online: Arc<Sources>,
    pub free: Arc<FreeSources>,
    pub catalogs: Arc<opds::Catalogs>,
    pub engine: Arc<suwayomi::Engine>,
    pub downloads: Arc<Downloads>,
    pub freedict: Arc<freedict::Client>,
    pub wiktionary: Arc<wiktionary::Client>,
    pub authors: Arc<crate::authors::Client>,
    /// Set while details are being written into files; stops it.
    pub embedding: Mutex<Option<Arc<AtomicBool>>>,
    /// Set while books are copied, moved or renamed; stops it.
    pub file_work: Mutex<Option<Arc<AtomicBool>>>,
    /// The last moves and new names, to undo them.
    pub last_files: Arc<Mutex<Vec<files::Step>>>,
    /// Reads aloud, in a process of its own.
    pub voice: Arc<biblion_voice::Voice>,
    /// The system's config folder, where the location note lives.
    pub config_dir: PathBuf,
    /// Why the Biblion folder could not be set up at this start, if so.
    pub location_trouble: Mutex<Option<String>>,
}

impl AppState {
    pub(crate) fn data_dir(&self) -> &Path {
        self.settings_path.parent().unwrap_or(&self.settings_path)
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
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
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

/// Like `blocking`, for work that is not only the library's.
async fn spawn<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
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
/// Opens a folder in the file manager. Only folders: a file could be a
/// program, and this never runs one.
#[tauri::command]
pub fn open_folder(app: tauri::AppHandle, path: PathBuf) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    if !path.is_absolute() || !path.is_dir() {
        return Err(CmdError::new("not_found", format!("{} is not a folder", path.display())));
    }
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| CmdError::new("io", format!("Cannot open folder {}: {e}", path.display())))
}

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
pub async fn list_series(state: State<'_, AppState>, text: Option<String>, offset: u32, limit: u32) -> CmdResult<Page<(String, u64)>> {
    let lib = state.lib.clone();
    let limit = limit.clamp(1, MAX_PAGE);
    blocking(move || lib.list_series(text.as_deref().filter(|t| !t.trim().is_empty()), offset, limit)).await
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
const MAX_BATCH: usize = 1_000_000;

fn batch(books: &[BookId]) -> CmdResult<()> {
    if books.len() > MAX_BATCH {
        return Err(CmdError::new("invalid_argument", "too many books in one request"));
    }
    Ok(())
}

#[tauri::command]
pub async fn add_to_shelf(state: State<'_, AppState>, shelf: i64, books: Vec<BookId>) -> CmdResult<usize> {
    batch(&books)?;
    let lib = state.lib.clone();
    blocking(move || lib.add_many_to_shelf(shelf, &books)).await
}

#[tauri::command]
pub async fn set_favorites(state: State<'_, AppState>, books: Vec<BookId>, favorite: bool) -> CmdResult<usize> {
    batch(&books)?;
    let lib = state.lib.clone();
    blocking(move || lib.set_many_favorite(&books, favorite)).await
}

#[tauri::command]
pub async fn set_finished(state: State<'_, AppState>, books: Vec<BookId>, finished: bool) -> CmdResult<usize> {
    batch(&books)?;
    let lib = state.lib.clone();
    blocking(move || lib.set_many_finished(&books, finished)).await
}

#[tauri::command]
pub async fn remove_from_shelf(state: State<'_, AppState>, shelf: i64, books: Vec<BookId>) -> CmdResult<usize> {
    batch(&books)?;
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

/// The same change in many books.
#[tauri::command]
pub async fn edit_books(state: State<'_, AppState>, ids: Vec<BookId>, edit: BulkEdit) -> CmdResult<usize> {
    batch(&ids)?;
    let lib = state.lib.clone();
    blocking(move || lib.edit_many(&ids, &edit)).await
}

// ── The library's files ──────────────────────────────────────────────────

/// The most steps shown before saying yes; the rest are counted.
const STEPS_SHOWN: usize = 200;

#[derive(Debug, Serialize)]
pub struct FilesPlan {
    pub steps: Vec<files::Step>,
    pub total: usize,
    pub bytes: u64,
    pub same: usize,
    pub missing: usize,
}

fn plan_files(lib: &Library, settings: &Settings, order: &files::Order) -> CmdResult<files::Plan> {
    batch(&order.books)?;
    let formats = order.books.iter().map(|id| lib.get_book(*id).map(|b| b.format)).collect::<biblion_core::Result<Vec<_>>>()?;
    if let Some(why) = files::unfit(order, &formats, &settings.roots, &settings.audio_roots) {
        return Err(CmdError::new("invalid_argument", why));
    }
    let plan = files::plan(lib, order)?;
    if let Some(folder) = &order.folder {
        if files::short_of(order.task, &plan, folder).is_some() {
            return Err(CmdError::new("no_space", "There is not enough free space in that folder"));
        }
    }
    Ok(plan)
}

/// What copying, moving or renaming would do.
#[tauri::command]
pub async fn files_plan(state: State<'_, AppState>, order: files::Order) -> CmdResult<FilesPlan> {
    let (lib, settings) = (state.lib.clone(), state.settings.lock().unwrap().clone());
    spawn(move || {
        let mut p = plan_files(&lib, &settings, &order)?;
        let total = p.steps.len();
        p.steps.truncate(STEPS_SHOWN);
        Ok(FilesPlan { steps: p.steps, total, bytes: p.bytes, same: p.same, missing: p.missing })
    })
    .await
}

/// Runs a list of steps with the library following each one.
async fn work_files(state: &AppState, task: files::Task, plan: impl FnOnce(&Library) -> CmdResult<Vec<files::Step>> + Send + 'static, on_progress: Channel<(usize, usize)>) -> CmdResult<files::Report> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = state.file_work.lock().unwrap();
        if running.is_some() {
            return Err(CmdError::new("busy", "Other files are being moved or copied"));
        }
        *running = Some(cancel.clone());
    }
    let (lib, data, settings, last) = (state.lib.clone(), state.data_dir().to_path_buf(), state.settings.lock().unwrap().clone(), state.last_files.clone());
    let result = spawn(move || {
        let steps = plan(&lib)?;
        let total = steps.len();
        let mut went = Vec::new();
        let report = files::run(
            task,
            &steps,
            &cancel,
            |s| {
                went.push(s.clone());
                lib.moved(s.id, &s.to).map_err(|e| e.to_string())
            },
            |i| drop(on_progress.send((i, total))),
        );
        if task != files::Task::Copy {
            let pairs: Vec<_> = went.iter().map(|s| (s.from.clone(), s.to.clone())).collect();
            if let Err(e) = relocate::follow(&data, &pairs) {
                tracing::warn!("the list of downloads was not updated: {e}");
            }
            let roots: Vec<PathBuf> = settings.roots.iter().chain(&settings.audio_roots).cloned().collect();
            files::tidy(&went, &roots);
            *last.lock().unwrap() = went;
        }
        tracing::info!(done = report.done, failed = report.failed.len(), "file work finished ({task:?})");
        Ok(report)
    })
    .await;
    *state.file_work.lock().unwrap() = None;
    result
}

/// Copies, moves or renames the books' files. The plan is made again, so
/// what changed since it was shown is taken into account.
#[tauri::command]
pub async fn files_run(state: State<'_, AppState>, order: files::Order, on_progress: Channel<(usize, usize)>) -> CmdResult<files::Report> {
    let settings = state.settings.lock().unwrap().clone();
    work_files(&state, order.task, move |lib| Ok(plan_files(lib, &settings, &order)?.steps), on_progress).await
}

/// Puts the files of the last move or new names back as they were.
#[tauri::command]
pub async fn files_undo(state: State<'_, AppState>, on_progress: Channel<(usize, usize)>) -> CmdResult<files::Report> {
    let last = std::mem::take(&mut *state.last_files.lock().unwrap());
    let back = last.into_iter().rev().map(|s| files::Step { id: s.id, from: s.to, to: s.from }).collect();
    let report = work_files(&state, files::Task::Move, move |_| Ok(back), on_progress).await;
    // Undone once: going back and forth would only confuse.
    state.last_files.lock().unwrap().clear();
    report
}

#[tauri::command]
pub fn files_cancel(state: State<'_, AppState>) {
    if let Some(c) = &*state.file_work.lock().unwrap() {
        c.store(true, std::sync::atomic::Ordering::SeqCst);
    }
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

// ── Authors ──────────────────────────────────────────────────────────────

#[tauri::command]
pub fn get_online_authors(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().online_authors.unwrap_or(false)
}

#[tauri::command]
pub fn set_online_authors(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.online_authors = Some(on);
        Ok(())
    })?;
    Ok(())
}

fn authors_allowed(state: &AppState) -> CmdResult<Arc<crate::authors::Client>> {
    if !state.settings.lock().unwrap().online_authors.unwrap_or(false) {
        return Err(CmdError::new("disabled", "Author photos and biographies are turned off in Settings"));
    }
    Ok(state.authors.clone())
}

/// Who the author is, kept from before or asked once.
#[tauri::command]
pub async fn author_info(state: State<'_, AppState>, name: String, lang: String) -> CmdResult<crate::authors::Lookup> {
    let authors = authors_allowed(&state)?;
    tauri::async_runtime::spawn_blocking(move || Ok(authors.info(&name, &lang)?))
        .await
        .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
}

/// The kept photo, as raw bytes; empty when there is none.
#[tauri::command]
pub fn author_photo(state: State<'_, AppState>, name: String, lang: String) -> CmdResult<tauri::ipc::Response> {
    let authors = authors_allowed(&state)?;
    Ok(tauri::ipc::Response::new(authors.photo(&name, &lang).unwrap_or_default()))
}

/// Forgets what was found or refused for this author; the page asks again.
#[tauri::command]
pub fn author_forget(state: State<'_, AppState>, name: String, lang: String) {
    state.authors.forget(&name, &lang)
}

#[tauri::command]
pub fn author_not_this(state: State<'_, AppState>, name: String, lang: String) -> CmdResult<()> {
    state.authors.not_this(&name, &lang).map_err(|e| CmdError::new("io", e.to_string()))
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

/// Some seconds of a track, as `Songs::piece` gives them.
#[tauri::command]
pub async fn music_piece(state: State<'_, AppState>, track: usize, from: f64, seconds: f64) -> CmdResult<tauri::ipc::Response> {
    let path = state.music.lock().unwrap().get(track).cloned().ok_or_else(|| CmdError::new("not_found", "no such track"))?;
    if !from.is_finite() || from < 0.0 || !seconds.is_finite() {
        return Err(CmdError::new("invalid_argument", "no such moment"));
    }
    let songs = state.songs.clone();
    sound(move || songs.piece(&path, from, seconds)).await
}

/// No more music for now.
#[tauri::command]
pub fn music_close(state: State<'_, AppState>) {
    state.songs.close();
}

/// The notes of an instrument of the ambience.
#[tauri::command]
pub async fn instrument(name: String) -> CmdResult<tauri::ipc::Response> {
    sound(move || crate::sound::read_instrument(&name)).await
}

async fn sound(read: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static) -> CmdResult<tauri::ipc::Response> {
    let bytes = tauri::async_runtime::spawn_blocking(read)
        .await
        .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
        .map_err(|e| CmdError::new("sound", e))?;
    Ok(tauri::ipc::Response::new(bytes))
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

/// What was read in the days `from..=to`, book by book.
#[tauri::command]
pub async fn reading_entries(state: State<'_, AppState>, from: String, to: String) -> CmdResult<Vec<biblion_core::stats::ReadingEntry>> {
    let lib = state.lib.clone();
    blocking(move || lib.reading_entries(&from, &to)).await
}

/// Corrects a book's day of reading; zero removes it.
#[tauri::command]
pub async fn set_reading(state: State<'_, AppState>, id: BookId, day: String, seconds: u32, pages: u32) -> CmdResult<()> {
    let lib = state.lib.clone();
    blocking(move || lib.set_reading(id, &day, seconds, pages)).await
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
    /// Books left in the library, as their files were not moved.
    pub kept: Vec<BookId>,
}

/// Why a book whose file is not found stays: its drive may only be unplugged.
pub const NOT_THERE: &str = "The file is not there. If it is on a drive, connect it and try again; to forget books whose files are gone, use Library health in Settings → Library.";

/// Moves the books' files to the system trash (so they can be restored)
/// and takes the books out of the library. A book whose file is not found
/// stays, with its notes and progress: its drive may be unplugged.
#[tauri::command]
pub async fn trash_books(state: State<'_, AppState>, ids: Vec<BookId>) -> CmdResult<TrashReport> {
    let lib = state.lib.clone();
    blocking(move || {
        let mut gone = Vec::new();
        let mut failed = Vec::new();
        let mut kept = Vec::new();
        for id in ids {
            let book = lib.get_book(id)?;
            let path = PathBuf::from(&book.path);
            if !path.exists() {
                kept.push(id);
                failed.push((book.path, NOT_THERE.to_string()));
                continue;
            }
            match trash::delete(&path) {
                Ok(()) => gone.push(id),
                Err(e) => {
                    kept.push(id);
                    failed.push((book.path, e.to_string()));
                }
            }
        }
        let removed = lib.remove_books(&gone)?;
        tracing::info!(removed, failed = failed.len(), "moved books to the trash");
        Ok(TrashReport { removed, failed, kept })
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
    if !on {
        state.downloads.pause_kind(Kind::Dictionary);
    }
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

// ── Reading aloud ────────────────────────────────────────────────────────

impl From<biblion_voice::VoiceError> for CmdError {
    fn from(e: biblion_voice::VoiceError) -> Self {
        let code = if matches!(e, biblion_voice::VoiceError::Cancelled) { "cancelled" } else { "voice" };
        CmdError::new(code, e.to_string())
    }
}

#[tauri::command]
pub fn voice_status(state: State<'_, AppState>) -> Vec<voice::Status> {
    voice::status(state.data_dir())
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
        state.downloads.pause_kind(Kind::Voice);
    }
    Ok(())
}

#[tauri::command]
pub fn remove_voice(state: State<'_, AppState>, id: String) -> CmdResult<Vec<voice::Status>> {
    let pack = voice_pack(&id)?;
    if state.downloads.pending(Kind::Voice, &id) {
        return Err(CmdError::new("busy", "The voices are already being downloaded"));
    }
    state.voice.stop();
    pack.remove(state.data_dir()).map_err(|e| CmdError::new("io", format!("Cannot remove the voices: {e}")))?;
    state.downloads.forget(Kind::Voice, &id);
    Ok(voice::status(state.data_dir()))
}

fn voice_pack(id: &str) -> CmdResult<&'static voice::Pack> {
    voice::pack(id).ok_or_else(|| CmdError::new("no_voice", "The voices are not downloaded yet"))
}

/// The sound of one sentence: 16-bit samples, one channel.
#[tauri::command]
pub async fn voice_say(state: State<'_, AppState>, pack: String, say: biblion_voice::Say) -> CmdResult<tauri::ipc::Response> {
    if say.text.chars().count() > biblion_voice::MAX_CHARS || !say.speed.is_finite() {
        return Err(CmdError::new("invalid_argument", "this is too long to say at once"));
    }
    let pack = voice_pack(&pack)?;
    let (voice, dir) = (state.voice.clone(), pack.dir(state.data_dir()));
    if !pack.status(state.data_dir()).installed {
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
    if !on {
        state.downloads.pause_kind(if source == Source::Librivox { Kind::Librivox } else { Kind::Gutenberg });
    }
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

/// The folder a service's downloads go to, once the user chose it.
fn folder_of(state: &AppState, service: Service) -> Option<PathBuf> {
    state.settings.lock().unwrap().download_folders.get(&service).cloned()
}

fn free_root(state: &AppState, source: Source) -> Option<PathBuf> {
    folder_of(state, service_of(source))
}

fn service_of(source: Source) -> Service {
    match source {
        Source::Gutenberg => Service::Gutenberg,
        Source::Librivox => Service::Librivox,
    }
}

/// The folder ready to receive, or why not.
fn ready_folder(state: &AppState, service: Service) -> Result<PathBuf, Stop> {
    let folder = folder_of(state, service).ok_or_else(|| Stop::Failed("Choose where these downloads go, in Settings → Library".into()))?;
    if !folder.is_dir() {
        // An unplugged drive: do not make a folder where it should be.
        return Err(Stop::Failed(format!("The folder {} is not available", folder.display())));
    }
    Ok(folder)
}

fn home(app: &tauri::AppHandle) -> PathBuf {
    use tauri::Manager;
    app.path().home_dir().unwrap_or_default()
}

#[tauri::command]
pub fn download_folders(app: tauri::AppHandle, state: State<'_, AppState>) -> Vec<FolderInfo> {
    folders::info(&state.settings.lock().unwrap(), &home(&app))
}

/// Sets where a service's downloads go. What was downloaded before stays
/// where it is.
#[tauri::command]
pub fn set_download_folder(app: tauri::AppHandle, state: State<'_, AppState>, service: Service, path: PathBuf) -> CmdResult<Vec<FolderInfo>> {
    let data = state.data_dir().to_path_buf();
    update_settings(&state, |s| folders::choose(s, service, &path, &data).map(|_| ()))?;
    Ok(download_folders(app, state))
}

#[tauri::command]
pub async fn free_search(state: State<'_, AppState>, source: Source, search: free::Search) -> CmdResult<FreePage> {
    let search = free::Search { page: search.page.min(200), ..search };
    free(&state, source, move |s| Ok(s.search(source, &search)?)).await
}

#[tauri::command]
pub async fn free_details(state: State<'_, AppState>, source: Source, id: String) -> CmdResult<FreeDetails> {
    let (lib, root) = (state.lib.clone(), free_root(&state, source));
    free(&state, source, move |s| {
        let mut book = s.details(source, &id)?;
        if let Some(path) = root.map(|r| free::place(source, &r, &book)) {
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

// ── Downloads ────────────────────────────────────────────────────────────

/// Gives the list now and at every change.
#[tauri::command]
pub fn watch_downloads(state: State<'_, AppState>, on_change: Channel<Vec<Item>>) {
    state.downloads.watch(on_change);
}

#[tauri::command]
pub fn add_download(state: State<'_, AppState>, kind: Kind, id: String, title: String, total: u64) {
    state.downloads.add(kind, id, title, total);
}

#[tauri::command]
pub fn pause_download(state: State<'_, AppState>, kind: Kind, id: String) {
    state.downloads.pause(kind, &id);
}

#[tauri::command]
pub fn resume_download(state: State<'_, AppState>, kind: Kind, id: String) {
    state.downloads.resume(kind, &id);
}

/// Cancels one, or takes it off the list when it is finished.
#[tauri::command]
pub fn remove_download(state: State<'_, AppState>, kind: Kind, id: String) {
    state.downloads.remove(kind, &id);
}

#[tauri::command]
pub fn clear_downloads(state: State<'_, AppState>) {
    state.downloads.clear();
}

/// Does one download of the list, from wherever it was. Always asks the
/// settings first: what is turned off does not go online.
pub fn run_download(state: &AppState, item: &Item, work: &Work) -> Result<Option<BookId>, Stop> {
    let allowed = {
        let s = state.settings.lock().unwrap();
        match item.kind {
            Kind::Gutenberg => s.free_sources.contains(&Source::Gutenberg),
            Kind::Librivox => s.free_sources.contains(&Source::Librivox),
            Kind::Dictionary => s.online_dictionaries.unwrap_or(false),
            Kind::Voice => s.online_voices.unwrap_or(false),
            Kind::Catalog => s.online_catalogs.unwrap_or(false),
            Kind::Suwayomi | Kind::Manga => s.online_manga.unwrap_or(false),
        }
    };
    if !allowed {
        return Err(Stop::NotAllowed);
    }
    match item.kind {
        Kind::Gutenberg => download_book(state, Source::Gutenberg, &item.id, work),
        Kind::Librivox => download_book(state, Source::Librivox, &item.id, work),
        Kind::Dictionary => download_dictionary(state, &item.id, work).map(|()| None),
        Kind::Voice => {
            let pack = voice::pack(&item.id).ok_or_else(|| Stop::Failed("These voices are not offered any more".into()))?;
            (work.plan)(pack.dir(state.data_dir()), pack.size());
            pack.download(state.data_dir(), work.cancel, work.progress)?;
            Ok(None)
        }
        Kind::Catalog => download_from_catalog(state, &item.id, work),
        Kind::Suwayomi => {
            (work.plan)(suwayomi::dir(state.data_dir()).join("download"), suwayomi::size());
            suwayomi::install(state.data_dir(), work.cancel, work.progress)?;
            Ok(None)
        }
        Kind::Manga => download_chapter(state, &item.id, work),
    }
}

/// A chapter, page by page through the engine, into the manga folder.
fn download_chapter(state: &AppState, id: &str, work: &Work) -> Result<Option<BookId>, Stop> {
    let folder = ready_folder(state, Service::Manga)?;
    let chapter: i64 = id.parse().map_err(|_| Stop::Failed("Not a chapter".into()))?;
    let engine = state.engine.clone();
    engine.touch();
    let port = engine.start(state.data_dir()).map_err(Stop::Cut)?;
    watch_engine(&engine);
    let temp = state.data_dir().join("manga-pages").join(id);
    let plan = |pages: u64| (work.plan)(temp.clone(), pages);
    let progress = |n: u64| {
        engine.touch();
        (work.progress)(n)
    };
    let path = manga::download(port, chapter, &folder, &temp, work.cancel, &plan, &progress).map_err(|e| match e {
        manga::Fail::Cancelled => Stop::Cancelled,
        manga::Fail::Cut(e) => Stop::Cut(e),
        manga::Fail::Failed(e) => Stop::Failed(e),
    })?;
    if let Err(e) = manga::remember(state.data_dir(), id, &path) {
        tracing::warn!("the saved chapter was not noted: {e}");
    }
    let root = path.parent().map(Path::to_path_buf).unwrap_or(folder);
    if let Err(e) = state.lib.scan(&ScanOptions { roots: vec![root], light: true, ..Default::default() }, &|_| {}) {
        tracing::warn!("the new chapter was not added at once: {e}");
    }
    Ok(state.lib.book_at(&path).ok().flatten())
}

/// Chapters already kept, among these, with their book once in the library.
#[tauri::command]
pub fn manga_saved(state: State<'_, AppState>, ids: Vec<String>) -> std::collections::HashMap<String, Option<BookId>> {
    let saved = manga::saved(state.data_dir());
    ids.into_iter()
        .filter_map(|id| {
            let path = saved.get(&id).filter(|p| p.is_file())?;
            Some((id, state.lib.book_at(path).ok().flatten()))
        })
        .collect()
}

// ── Manga engine ─────────────────────────────────────────────────────────

#[tauri::command]
pub fn get_online_manga(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().online_manga.unwrap_or(false)
}

/// Turning it off stops the engine and its download.
#[tauri::command]
pub fn set_online_manga(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.online_manga = Some(on);
        Ok(())
    })?;
    if !on {
        state.downloads.pause_kind(Kind::Suwayomi);
        state.downloads.pause_kind(Kind::Manga);
        let engine = state.engine.clone();
        std::thread::spawn(move || engine.stop());
    }
    Ok(())
}

#[tauri::command]
pub fn manga_engine(state: State<'_, AppState>) -> suwayomi::Status {
    state.engine.status(state.data_dir())
}

/// Once started, the engine rests by itself when nothing used it for a while.
fn watch_engine(engine: &Arc<suwayomi::Engine>) {
    if !engine.begin_watch() {
        return;
    }
    let engine = engine.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(30));
        if !engine.running() {
            break engine.end_watch();
        }
        if engine.idle_for() > suwayomi::IDLE {
            engine.stop();
            break engine.end_watch();
        }
    });
}

/// Runs `f` with the engine's port, starting it if needed; while it is
/// started this way, it is watched and rests once idle.
async fn with_engine<T: Send + 'static>(state: &State<'_, AppState>, f: impl FnOnce(u16) -> Result<T, String> + Send + 'static) -> CmdResult<T> {
    if !state.settings.lock().unwrap().online_manga.unwrap_or(false) {
        return Err(CmdError::new("disabled", "Manga is turned off in Settings"));
    }
    let (engine, data) = (state.engine.clone(), state.data_dir().to_path_buf());
    tauri::async_runtime::spawn_blocking(move || {
        engine.touch();
        let port = engine.start(&data).map_err(|e| CmdError::new("engine", e))?;
        watch_engine(&engine);
        let out = f(port).map_err(|e| CmdError::new("engine", e));
        engine.touch();
        out
    })
    .await
    .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
}

/// Starts the engine and waits until it answers.
#[tauri::command]
pub async fn start_manga_engine(state: State<'_, AppState>) -> CmdResult<suwayomi::Status> {
    with_engine(&state, |_| Ok(())).await?;
    Ok(state.engine.status(state.data_dir()))
}

/// A question for the engine (its GraphQL), started if needed.
#[tauri::command]
pub async fn manga_query(state: State<'_, AppState>, query: String, variables: Option<serde_json::Value>) -> CmdResult<serde_json::Value> {
    let body = serde_json::json!({ "query": query, "variables": variables.unwrap_or_default() });
    with_engine(&state, move |port| suwayomi::query(port, &body)).await
}

#[tauri::command]
pub async fn manga_image(state: State<'_, AppState>, path: String) -> CmdResult<tauri::ipc::Response> {
    Ok(tauri::ipc::Response::new(with_engine(&state, move |port| suwayomi::image(port, &path)).await?))
}

#[tauri::command]
pub async fn stop_manga_engine(state: State<'_, AppState>) -> CmdResult<suwayomi::Status> {
    let (engine, data) = (state.engine.clone(), state.data_dir().to_path_buf());
    let e = engine.clone();
    tauri::async_runtime::spawn_blocking(move || e.stop()).await.map_err(|e| CmdError::new("internal", e.to_string()))?;
    Ok(engine.status(&data))
}

/// Removes the engine with everything it kept (its extensions and library).
#[tauri::command]
pub async fn remove_manga_engine(state: State<'_, AppState>) -> CmdResult<suwayomi::Status> {
    let (engine, data) = (state.engine.clone(), state.data_dir().to_path_buf());
    let d = data.clone();
    let e = engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        e.stop();
        suwayomi::remove(&d)
    })
    .await
    .map_err(|e| CmdError::new("internal", e.to_string()))?
    .map_err(|e| CmdError::new("io", format!("Cannot remove the manga engine: {e}")))?;
    Ok(engine.status(&data))
}

// ── OPDS catalogues ──────────────────────────────────────────────────────

#[tauri::command]
pub fn get_online_catalogs(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().online_catalogs.unwrap_or(false)
}

/// Turning it off also stops their downloads.
#[tauri::command]
pub fn set_online_catalogs(state: State<'_, AppState>, on: bool) -> CmdResult<()> {
    update_settings(&state, |s| {
        s.online_catalogs = Some(on);
        Ok(())
    })?;
    if !on {
        state.downloads.pause_kind(Kind::Catalog);
    }
    Ok(())
}

#[tauri::command]
pub fn list_catalogs(state: State<'_, AppState>) -> Vec<CatalogInfo> {
    state.settings.lock().unwrap().catalogs.iter().map(CatalogInfo::from).collect()
}

fn catalog(state: &AppState, id: &str) -> CmdResult<Catalog> {
    let s = state.settings.lock().unwrap();
    if !s.online_catalogs.unwrap_or(false) {
        return Err(CmdError::new("disabled", "Catalogs are turned off in Settings"));
    }
    s.catalogs.iter().find(|c| c.id == id).cloned().ok_or_else(|| CmdError::new("not_found", "This catalog is no longer here"))
}

async fn in_background<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
}

/// Adds a catalogue once its first page has been read: an address that is
/// not one is said at once, not later.
#[tauri::command]
pub async fn add_catalog(state: State<'_, AppState>, name: String, url: String, user: Option<String>, password: Option<String>) -> CmdResult<CatalogInfo> {
    if !state.settings.lock().unwrap().online_catalogs.unwrap_or(false) {
        return Err(CmdError::new("disabled", "Catalogs are turned off in Settings"));
    }
    let url = opds::address(&url).map_err(|m| CmdError::new("invalid", m))?.to_string();
    let user = user.map(|u| u.trim().to_owned()).filter(|u| !u.is_empty());
    let password = password.filter(|p| !p.is_empty() && user.is_some());
    let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
    let mut c = Catalog { id, name: name.trim().chars().take(60).collect(), url, user, password };
    let (catalogs, probe) = (state.catalogs.clone(), c.clone());
    let feed = in_background(move || Ok(catalogs.feed(&probe, "")?)).await?;
    if c.name.is_empty() {
        c.name = if feed.title.is_empty() { "Catalog".into() } else { feed.title.chars().take(60).collect() };
    }
    let info = CatalogInfo::from(&c);
    update_settings(&state, |s| {
        s.catalogs.push(c);
        Ok(())
    })?;
    Ok(info)
}

/// Forgets a catalogue and its login; the books taken from it stay.
#[tauri::command]
pub fn remove_catalog(state: State<'_, AppState>, id: String) -> CmdResult<Vec<CatalogInfo>> {
    update_settings(&state, |s| {
        s.catalogs.retain(|c| c.id != id);
        Ok(())
    })?;
    Ok(list_catalogs(state))
}

#[tauri::command]
pub async fn catalog_feed(state: State<'_, AppState>, id: String, url: String) -> CmdResult<Feed> {
    let (c, catalogs) = (catalog(&state, &id)?, state.catalogs.clone());
    in_background(move || Ok(catalogs.feed(&c, &url)?)).await
}

#[tauri::command]
pub async fn catalog_cover(state: State<'_, AppState>, id: String, url: String) -> CmdResult<tauri::ipc::Response> {
    let (c, catalogs) = (catalog(&state, &id)?, state.catalogs.clone());
    Ok(tauri::ipc::Response::new(in_background(move || Ok(catalogs.cover(&c, &url)?)).await?))
}

/// The books of the list already in the library, by their place in it.
#[tauri::command]
pub fn catalog_have(state: State<'_, AppState>, wanted: Vec<Wanted>) -> Vec<Option<BookId>> {
    let root = folder_of(&state, Service::Catalog);
    let catalogs = state.settings.lock().unwrap().catalogs.clone();
    wanted
        .iter()
        .map(|w| {
            let c = catalogs.iter().find(|c| c.id == w.catalog)?;
            let path = opds::target(root.as_ref()?, c, w);
            if path.exists() { state.lib.book_at(&path).ok().flatten() } else { None }
        })
        .collect()
}

fn download_from_catalog(state: &AppState, id: &str, work: &Work) -> Result<Option<BookId>, Stop> {
    let w: Wanted = serde_json::from_str(id).map_err(|_| Stop::Failed("This download cannot be read".into()))?;
    let c = catalog(state, &w.catalog).map_err(|e| Stop::Failed(e.message))?;
    if Format::from_extension(&w.format).is_none() {
        return Err(Stop::Failed("Biblion cannot open this kind of file".into()));
    }
    let root = ready_folder(state, Service::Catalog)?;
    let path = opds::target(&root, &c, &w);
    (work.plan)(free::gathering(&path), 0);
    state.catalogs.download(&c, &w, &path, work.cancel, work.progress)?;
    relocate::remember(state.data_dir(), Service::Catalog, &path);
    let folder = path.parent().map(PathBuf::from).into_iter().collect();
    if let Err(e) = state.lib.scan(&ScanOptions { roots: folder, light: true, ..Default::default() }, &|_| {}) {
        tracing::info!("downloaded book waits for the next scan: {e}");
    }
    Ok(state.lib.book_at(&path).ok().flatten())
}

/// The book's id, or nothing when another scan was running: that book shows up
/// with the next one.
fn download_book(state: &AppState, source: Source, id: &str, work: &Work) -> Result<Option<BookId>, Stop> {
    let root = ready_folder(state, service_of(source))?;
    let book = state.free.details(source, id).map_err(FreeError::from)?;
    let path = free::place(source, &root, &book);
    (work.plan)(free::gathering(&path), book.size);
    state.free.download(source, &book, &path, work.cancel, work.progress)?;
    relocate::remember(state.data_dir(), service_of(source), &path);
    let folder = path.parent().map(PathBuf::from).into_iter().collect();
    let opts = match source {
        Source::Gutenberg => ScanOptions { roots: folder, light: true, ..Default::default() },
        Source::Librivox => ScanOptions { audio_roots: folder, light: true, ..Default::default() },
    };
    // The book is already saved: whatever happens here, a scan finds it.
    if let Err(e) = state.lib.scan(&opts, &|_| {}) {
        tracing::info!("downloaded book waits for the next scan: {e}");
    }
    Ok(state.lib.book_at(&path).ok().flatten())
}

/// Downloads and installs a dictionary. An older edition of the same one is
/// removed once the new one is in place.
fn download_dictionary(state: &AppState, id: &str, work: &Work) -> Result<(), Stop> {
    let lib = &state.lib;
    // Next to the dictionaries: same disk.
    let dir = lib.dictionaries_dir().join(".download").join(free::file_name(id));
    std::fs::create_dir_all(&dir).map_err(FreeError::from)?;
    (work.plan)(dir.clone(), 0);
    let (file, prefix) = if id.starts_with("wiktionary-") {
        state.wiktionary.download(id, &dir, work.cancel, work.progress)
    } else {
        state.freedict.download(id, &dir, work.cancel, work.progress)
    }?;
    let failed = |e: biblion_core::Error| Stop::Failed(e.to_string());
    let older: Vec<_> = lib.list_dictionaries().into_iter().filter(|d| d.id.starts_with(&prefix)).collect();
    let installed = lib.install_dictionary(&file);
    let _ = std::fs::remove_dir_all(&dir);
    installed.map_err(failed)?;
    for d in older {
        lib.remove_dictionary(&d.id).map_err(failed)?;
    }
    Ok(())
}

// ── The Biblion folder ───────────────────────────────────────────────────

#[derive(Serialize)]
pub struct BiblionFolder {
    /// None until the user chose it.
    pub folder: Option<PathBuf>,
    pub suggested: PathBuf,
    /// Where the library's own data is now.
    pub data: PathBuf,
    /// A move that failed at this start.
    pub trouble: Option<String>,
}

#[tauri::command]
pub fn biblion_folder(app: tauri::AppHandle, state: State<'_, AppState>) -> BiblionFolder {
    BiblionFolder {
        folder: state.settings.lock().unwrap().biblion_folder.clone(),
        suggested: location::suggested(&home(&app)),
        data: state.data_dir().to_path_buf(),
        trouble: state.location_trouble.lock().unwrap().clone(),
    }
}

/// Why a folder cannot be the Biblion folder, if it cannot.
pub fn unfit_for_biblion(path: &Path, home_dir: &Path, data: &Path) -> Option<String> {
    if !path.is_absolute() {
        return Some("Choose a whole folder path".into());
    }
    let bare = path.parent().is_none() || path.parent().is_some_and(|p| p.parent().is_none()) && cfg!(windows);
    if bare || path == home_dir {
        return Some("Choose or make a folder of its own for Biblion, not the whole drive or your home folder".into());
    }
    if path.starts_with(data) || (data.starts_with(path) && path.join(location::DATA) != data) {
        return Some("Biblion keeps its own data there; choose another folder".into());
    }
    if let Err(e) = std::fs::create_dir_all(path) {
        return Some(format!("Cannot make the folder {}: {e}", path.display()));
    }
    let probe = path.join(".biblion-write-test");
    match std::fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(probe);
            None
        }
        Err(e) => Some(format!("Biblion cannot write in {}: {e}", path.display())),
    }
}

/// Makes `path` the Biblion folder: its download folders are made, and the
/// library's data moves there when Biblion starts again (now).
#[tauri::command]
pub fn choose_biblion_folder(app: tauri::AppHandle, state: State<'_, AppState>, path: PathBuf, bring: Option<bool>) -> CmdResult<()> {
    let data = state.data_dir().to_path_buf();
    if let Some(why) = unfit_for_biblion(&path, &home(&app), &data) {
        return Err(CmdError::new("invalid_argument", why));
    }
    let path = path.canonicalize().map_err(|e| CmdError::new("io", e.to_string()))?;
    let target = path.join(location::DATA);
    // Services kept in the old Biblion folder follow it to the new one.
    let old = state.settings.lock().unwrap().biblion_folder.clone();
    let following: Vec<(Service, PathBuf)> = match &old {
        Some(old) => state.settings.lock().unwrap().download_folders.iter().filter(|(_, f)| f.starts_with(old)).map(|(s, f)| (*s, f.clone())).collect(),
        None => Vec::new(),
    };
    update_settings(&state, |s| {
        s.biblion_folder = Some(path.clone());
        for (service, _) in &following {
            s.download_folders.remove(service);
        }
        // Downloads without a folder of their own go into the Biblion folder.
        folders::fill_defaults(s, &path, &target);
        Ok(())
    })?;
    if bring.unwrap_or(true) {
        for (service, from) in following {
            if let Some(to) = folder_of(&state, service) {
                if let Err(e) = relocate::bring(&data, service, &from, &to) {
                    tracing::warn!("{service:?} downloads stay in {}: {e}", from.display());
                }
            }
        }
    }
    let note = location::Note { home: path, move_from: (target != data).then_some(data) };
    location::write_note(&state.config_dir, &note).map_err(|e| CmdError::new("io", e.to_string()))?;
    state.engine.stop();
    app.restart();
}

/// What would move with a service's folder.
#[tauri::command]
pub fn download_folder_plan(state: State<'_, AppState>, service: Service) -> relocate::Plan {
    match folder_of(&state, service) {
        Some(folder) => relocate::plan(state.data_dir(), service, &folder),
        None => relocate::Plan::default(),
    }
}

/// Gives a service a new folder; with `bring`, what it downloaded before
/// moves there too (only that: never the user's own files).
#[tauri::command]
pub async fn change_download_folder(app: tauri::AppHandle, state: State<'_, AppState>, service: Service, path: PathBuf, bring: bool) -> CmdResult<relocate::Moved> {
    let data = state.data_dir().to_path_buf();
    if let Some(why) = unfit_for_downloads(&path, &home(&app), &data) {
        return Err(CmdError::new("invalid_argument", why));
    }
    let old = folder_of(&state, service);
    update_settings(&state, |s| folders::choose(s, service, &path, &data).map(|_| ()))?;
    let new = folder_of(&state, service).unwrap_or(path);
    let Some(old) = old.filter(|o| bring && *o != new) else { return Ok(relocate::Moved::default()) };
    let lib = state.lib.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let moved = relocate::bring(&data, service, &old, &new).map_err(|e| CmdError::new("io", e.to_string()))?;
        // The library follows the books it knows, with their progress and notes.
        let opts = if service.audio() {
            ScanOptions { audio_roots: vec![old, new], light: true, ..Default::default() }
        } else {
            ScanOptions { roots: vec![old, new], light: true, ..Default::default() }
        };
        if let Err(e) = lib.scan(&opts, &|_| {}) {
            tracing::warn!("the moved books wait for the next scan: {e}");
        }
        Ok(moved)
    })
    .await
    .map_err(|e| CmdError::new("internal", format!("background task failed: {e}")))?
}

/// Why a folder cannot receive downloads, if it cannot.
pub fn unfit_for_downloads(path: &Path, home_dir: &Path, data: &Path) -> Option<String> {
    if !path.is_absolute() {
        return Some("Choose a whole folder path".into());
    }
    if path.parent().is_none() || path == home_dir {
        return Some("Choose a folder of its own, not the whole drive or your home folder".into());
    }
    if path.starts_with(data) || data.starts_with(path) {
        return Some("Biblion keeps its own data there; choose another folder".into());
    }
    if let Err(e) = std::fs::create_dir_all(path) {
        return Some(format!("Cannot make the folder {}: {e}", path.display()));
    }
    let probe = path.join(".biblion-write-test");
    match std::fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(probe);
            None
        }
        Err(e) => Some(format!("Biblion cannot write in {}: {e}", path.display())),
    }
}
