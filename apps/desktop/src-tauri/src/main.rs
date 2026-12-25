// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backup;
mod commands;
mod anilist;
mod gcd;
mod media;
mod music;
mod downloads;
mod files;
mod folders;
mod free;
mod opds;
mod freedict;
mod gutenberg;
mod librivox;
mod online;
mod openlibrary;
mod protocols;
mod sound;
mod location;
mod manga;
mod relocate;
mod suwayomi;
mod settings;
mod voice;
mod watcher;
mod updates;
mod wiktionary;
mod authors;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use biblion_core::Library;
use tauri::{Emitter, Manager, Runtime, UriSchemeContext, UriSchemeResponder};

use commands::AppState;
use settings::Settings;

/// Registers an async URI scheme whose handler reads from disk on the
/// blocking pool, so serving covers never stalls the web view.
fn file_scheme<R: Runtime>(
    handler: fn(&Library, &str, Option<&str>) -> tauri::http::Response<Vec<u8>>,
) -> impl Fn(UriSchemeContext<'_, R>, tauri::http::Request<Vec<u8>>, UriSchemeResponder) + Send + Sync + 'static {
    move |ctx, request, responder| {
        let lib = ctx.app_handle().try_state::<AppState>().map(|s| s.lib.clone());
        let path = request.uri().path().to_owned();
        let range = request.headers().get(tauri::http::header::RANGE).and_then(|v| v.to_str().ok()).map(str::to_owned);
        tauri::async_runtime::spawn_blocking(move || {
            let response = match lib {
                Some(lib) => handler(&lib, &path, range.as_deref()),
                None => tauri::http::Response::builder().status(503).body(b"library not ready".to_vec()).unwrap(),
            };
            responder.respond(response);
        });
    }
}

/// WebKitGTK keeps hundreds of megabytes of graphics memory when it paints on
/// the graphics card, and gives none back: with an integrated one, a long
/// comic took the memory of the whole computer. Painting on the processor
/// looks the same, and the card still puts the window together.
#[cfg(target_os = "linux")]
fn paint_on_the_processor() {
    const KEY: &str = "WEBKIT_SKIA_ENABLE_CPU_RENDERING";
    if std::env::var_os(KEY).is_none() {
        // SAFETY: the first thing `main` does, before there is any other thread.
        unsafe { std::env::set_var(KEY, "1") };
    }
}

fn main() {
    // Started by itself only to speak: no window, and nothing else.
    let mut args = std::env::args_os().skip(1);
    if let (Some(first), Some(dir)) = (args.next(), args.next()) {
        if first == biblion_voice::WORKER {
            return biblion_voice::serve(dir.as_ref());
        }
    }

    #[cfg(target_os = "linux")]
    paint_on_the_processor();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,lopdf=error".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Pending::default())
        .register_asynchronous_uri_scheme_protocol("thumb", file_scheme(protocols::thumbnail))
        .register_asynchronous_uri_scheme_protocol("book", file_scheme(protocols::book_file))
        .register_asynchronous_uri_scheme_protocol("comic", file_scheme(protocols::comic_page))
        .register_asynchronous_uri_scheme_protocol("media", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let file = app.try_state::<AppState>().and_then(|s| s.media_file(request.uri().path().trim_start_matches('/')));
                let range = request.headers().get(tauri::http::header::RANGE).and_then(|v| v.to_str().ok());
                responder.respond(protocols::media_file(file.as_deref(), range));
            });
        })
        .setup(|app| {
            // BIBLION_DATA_DIR lets development and testing use a separate library.
            let config_dir = app.path().app_config_dir()?;
            let (data_dir, biblion, trouble) = match std::env::var_os("BIBLION_DATA_DIR") {
                Some(dir) => (PathBuf::from(dir), None, None),
                None => find_biblion(app, &config_dir)?,
            };
            tracing::info!("library data: {}", data_dir.display());
            let lib = Arc::new(Library::open(&data_dir)?);
            let settings_path = data_dir.join("settings.json");
            let mut settings = Settings::load(&settings_path);
            if let Some(b) = &biblion {
                settings.biblion_folder = Some(b.clone());
                let before = settings.download_folders.clone();
                folders::fill_defaults(&mut settings, b, &data_dir);
                if settings.download_folders != before {
                    if let Err(e) = settings.save(&settings_path) {
                        tracing::warn!("settings were not saved: {e}");
                    }
                }
            }
            let handle = app.handle().clone();
            let watcher = watcher::FolderWatcher::start(lib.clone(), move |report| {
                let _ = handle.emit("library-changed", report);
            });
            watcher.set_roots(settings.watched_roots());
            if settings.auto_backup.unwrap_or(true) {
                // A daily copy of the user's data, off the startup path.
                let (lib, settings, dir) = (lib.clone(), settings.clone(), data_dir.clone());
                std::thread::spawn(move || match backup::auto_backup(&lib, &settings, &dir) {
                    Ok(Some(b)) => tracing::info!("automatic backup: {}", b.path),
                    Ok(None) => {}
                    Err(e) => tracing::warn!("automatic backup failed: {e}"),
                });
            }
            let handle = app.handle().clone();
            let media = media::start(Arc::new(move |name| handle.try_state::<AppState>()?.media_file(name))).unwrap_or_else(|e| {
                tracing::warn!("audio will not play: {e}");
                String::new()
            });
            let downloads = Arc::new(downloads::Downloads::load(data_dir.join("downloads.json")));
            app.manage(AppState {
                lib,
                settings: Mutex::new(settings),
                settings_path,
                watcher,
                media,
                music: Mutex::new(Vec::new()),
                songs: Default::default(),
                online: Arc::new(online::Sources::default()),
                free: Default::default(),
                catalogs: Default::default(),
                engine: Default::default(),
                downloads: downloads.clone(),
                freedict: Default::default(),
                wiktionary: Default::default(),
                authors: Arc::new(authors::Client::new(&data_dir)),
                embedding: Default::default(),
                file_work: Default::default(),
                last_files: Default::default(),
                voice: Default::default(),
                config_dir,
                location_trouble: Mutex::new(trouble),
            });
            let handle = app.handle().clone();
            downloads.start(Arc::new(move |item, work| commands::run_download(&handle.state::<AppState>(), item, work)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_roots,
            commands::add_root,
            commands::remove_root,
            commands::get_audio_roots,
            commands::add_audio_root,
            commands::remove_audio_root,
            commands::audio_book,
            commands::get_reader_settings,
            commands::set_reader_settings,
            commands::get_ui_settings,
            commands::set_ui_settings,
            commands::get_ambience_settings,
            commands::get_music,
            commands::set_music_folder,
            commands::music_piece,
            commands::music_close,
            commands::instrument,
            commands::get_watch_folders,
            commands::set_watch_folders,
            commands::set_ambience_settings,
            commands::data_dir,
            commands::analyze_book,
            commands::scan,
            commands::cancel_scan,
            commands::is_scanning,
            commands::list_books,
            commands::correct_search,
            commands::get_book,
            commands::stats,
            commands::list_authors,
            commands::list_series,
            commands::set_favorite,
            commands::list_shelves,
            commands::create_shelf,
            commands::rename_shelf,
            commands::delete_shelf,
            commands::list_tags,
            commands::list_languages,
            commands::set_in_shelf,
            commands::remove_from_shelf,
            commands::add_to_shelf,
            commands::set_favorites,
            commands::set_finished,
            commands::edit_books,
            commands::files_plan,
            commands::files_run,
            commands::files_undo,
            commands::files_cancel,
            commands::book_shelves,
            commands::set_progress,
            commands::comic_pages,
            commands::books_without_cover,
            commands::set_cover,
            commands::export_backup,
            commands::inspect_backup,
            commands::restore_backup,
            commands::list_auto_backups,
            commands::backups_dir,
            commands::get_auto_backup,
            commands::set_auto_backup,
            commands::save_text_file,
            commands::log_reading,
            commands::reading_stats,
            commands::reading_entries,
            commands::set_reading,
            commands::duplicates,
            commands::health_counts,
            commands::problem_books,
            commands::forget_books,
            commands::trash_books,
            commands::reread_books,
            commands::forget_missing,
            commands::list_dictionaries,
            commands::define,
            commands::install_dictionary,
            commands::remove_dictionary,
            commands::get_online_dictionaries,
            commands::set_online_dictionaries,
            commands::watch_downloads,
            commands::add_download,
            commands::pause_download,
            commands::resume_download,
            commands::remove_download,
            commands::clear_downloads,
            commands::get_online_voices,
            commands::open_folder,
            updates::update_how,
            updates::update_check,
            updates::update_install,
            updates::update_restart,
            updates::get_check_updates,
            updates::set_check_updates,
            commands::set_online_voices,
            commands::dictionary_offers,
            commands::voice_status,
            commands::remove_voice,
            commands::voice_say,
            commands::voice_cancel,
            commands::voice_stop,
            commands::add_annotation,
            commands::update_annotation,
            commands::delete_annotation,
            commands::book_annotations,
            commands::list_annotations,
            commands::annotation_counts,
            commands::update_metadata,
            commands::read_image,
            commands::cover_from_file,
            commands::get_online_metadata,
            commands::set_online_metadata,
            commands::get_online_comics,
            commands::set_online_comics,
            commands::get_free_sources,
            commands::get_online_catalogs,
            commands::set_online_catalogs,
            commands::list_catalogs,
            commands::download_folders,
            commands::get_online_manga,
            commands::set_online_manga,
            commands::manga_engine,
            commands::start_manga_engine,
            commands::manga_query,
            commands::manga_image,
            commands::manga_saved,
            commands::biblion_folder,
            commands::choose_biblion_folder,
            commands::download_folder_plan,
            commands::change_download_folder,
            commands::stop_manga_engine,
            commands::remove_manga_engine,
            commands::set_download_folder,
            commands::add_catalog,
            commands::remove_catalog,
            commands::catalog_feed,
            commands::catalog_cover,
            commands::catalog_have,
            commands::set_free_source,
            commands::free_search,
            commands::free_details,
            commands::free_cover,
            commands::md_search,
            commands::md_details,
            commands::md_cover,
            commands::get_online_authors,
            commands::set_online_authors,
            commands::author_info,
            commands::author_photo,
            commands::author_not_this,
            commands::author_forget,
            commands::md_apply_cover,
            commands::embed_plan,
            commands::embed_details,
            commands::cancel_embed,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Biblion")
        .run(|app, event| {
            // The manga engine never outlives Biblion.
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                app.state::<commands::AppState>().engine.stop();
            }
        });
}

/// Where this start's data is. An unplugged Biblion folder is asked about
/// until it is back, found elsewhere, or the user gives up.
fn find_biblion(app: &tauri::App, config_dir: &Path) -> Result<(PathBuf, Option<PathBuf>, Option<String>), Box<dyn std::error::Error>> {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let legacy = app.path().app_data_dir()?;
    let spanish = std::env::var("LANG").unwrap_or_default().starts_with("es");
    loop {
        let (found, trouble) = location::resolve(config_dir, &legacy);
        match found {
            location::Found::NotChosen { data } => return Ok((data, None, trouble)),
            location::Found::Ready { home, data } => return Ok((data, Some(home), trouble)),
            location::Found::Missing { home } => {
                let (title, text, again, find) = if spanish {
                    ("No se encuentra la carpeta de Biblion", format!("Biblion guarda tu biblioteca en {}, pero no está. Si está en un disco externo, conéctalo y pulsa «Reintentar».", home.display()), "Reintentar", "Buscarla…")
                } else {
                    ("Biblion's folder is missing", format!("Biblion keeps your library in {}, but it is not there. If it is on an external drive, plug it in and choose \u{201c}Try again\u{201d}.", home.display()), "Try again", "Find it…")
                };
                let retry = app.dialog().message(text).title(title).kind(MessageDialogKind::Warning).buttons(MessageDialogButtons::OkCancelCustom(again.into(), find.into())).blocking_show();
                if retry {
                    continue;
                }
                let Some(picked) = app.dialog().file().set_title(find).blocking_pick_folder().and_then(|p| p.into_path().ok()) else {
                    std::process::exit(0);
                };
                // Either the Biblion folder or its Data folder will do.
                let home = if picked.join(location::DATA).is_dir() { picked } else if picked.ends_with(location::DATA) { picked.parent().map(Path::to_path_buf).unwrap_or(picked) } else { continue };
                location::write_note(config_dir, &location::Note { home, move_from: None })?;
            }
        }
    }
}
