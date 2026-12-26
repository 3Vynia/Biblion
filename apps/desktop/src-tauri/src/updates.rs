//! New versions of Biblion, installed from inside it.
//!
//! The list of the newest version (`latest.json`, made by the release build)
//! is read from GitHub only when the user asks, or when they turned on
//! looking at each start. What is downloaded must carry the signature of
//! Biblion's own key, or it is not installed.

use std::sync::Mutex;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::backup;
use crate::commands::{AppState, CmdError};

use crate::online::USER_AGENT;

/// The version found by the last look, ready to be installed.
#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

/// How this copy of Biblion was installed, so how it can be updated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// AppImage or Windows: the new version replaces this one by itself.
    Itself,
    /// A .deb or .rpm package: the system asks for the password to install it.
    Password,
    /// Built from the code, or a kind Biblion cannot update: only a link.
    Manual,
}

pub fn how(bundle: Option<BundleType>) -> How {
    match bundle {
        Some(BundleType::AppImage | BundleType::Nsis | BundleType::Msi) => How::Itself,
        Some(BundleType::Deb | BundleType::Rpm) => How::Password,
        _ => How::Manual,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub version: String,
    pub current: String,
    /// Seconds since 1970, when the version came out.
    pub date: Option<i64>,
    pub notes: Option<String>,
    /// The changelog as the new version has it, in the user's language, so
    /// Biblion can say what it brings before it is installed.
    pub changes: Option<String>,
    pub how: How,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: u64,
    pub total: Option<u64>,
}

fn failed(e: impl std::fmt::Display) -> CmdError {
    CmdError::new("update", format!("Could not look for a new version: {e}"))
}

#[tauri::command]
pub fn update_how() -> How {
    how(tauri::utils::platform::bundle_type())
}

#[tauri::command]
pub fn get_check_updates(state: State<'_, AppState>) -> bool {
    state.settings.lock().unwrap().check_updates.unwrap_or(false)
}

#[tauri::command]
pub fn set_check_updates(state: State<'_, AppState>, on: bool) -> Result<(), CmdError> {
    let mut settings = state.settings.lock().unwrap();
    let mut next = settings.clone();
    next.check_updates = Some(on);
    next.save(&state.settings_path).map_err(|e| CmdError::new("io", format!("cannot save settings: {e}")))?;
    *settings = next;
    Ok(())
}

/// Looks for a newer version. `None` when this one is the newest.
#[tauri::command]
pub async fn update_check(app: AppHandle, pending: State<'_, Pending>, lang: Option<String>) -> Result<Option<Found>, CmdError> {
    let builder = app.updater_builder().header("User-Agent", USER_AGENT).map_err(failed)?;
    let update = builder.build().map_err(failed)?.check().await.map_err(|e| match e {
        tauri_plugin_updater::Error::Reqwest(_) => CmdError::new("offline", "Biblion could not reach GitHub. Check the connection and try again."),
        e => failed(e),
    })?;
    let mut found = update.as_ref().map(|u| Found {
        version: u.version.clone(),
        current: u.current_version.clone(),
        date: u.date.map(|d| d.unix_timestamp()),
        notes: u.body.clone().filter(|b| !b.trim().is_empty()),
        changes: None,
        how: update_how(),
    });
    *pending.0.lock().unwrap() = update;
    if let Some(f) = found.as_mut() {
        let (version, lang) = (f.version.clone(), lang.unwrap_or_default());
        f.changes = tauri::async_runtime::spawn_blocking(move || changes_of(&version, &lang)).await.ok().flatten();
    }
    Ok(found)
}

/// The changelog of a version, from its tag on GitHub; nothing when it cannot
/// be had, and the update is offered all the same.
fn changes_of(version: &str, lang: &str) -> Option<String> {
    let file = changelog_file(lang);
    let http = crate::online::Http::new("GitHub", std::time::Duration::ZERO);
    let bytes = http.get(&format!("https://raw.githubusercontent.com/3Vynia/Biblion/v{version}/{file}"), &[], 1 << 20).ok()?;
    String::from_utf8(bytes).ok().filter(|t| t.contains("## "))
}

fn changelog_file(lang: &str) -> &'static str {
    if lang.starts_with("es") { "apps/desktop/src/locales/changelog.es.md" } else { "CHANGELOG.md" }
}

/// Downloads the version found, checks its signature and installs it, after
/// a backup of the user's data. On Windows the installer closes Biblion and
/// opens it again; elsewhere `update_restart` does.
#[tauri::command]
pub async fn update_install(app: AppHandle, pending: State<'_, Pending>, progress: Channel<Progress>) -> Result<(), CmdError> {
    if update_how() == How::Manual {
        return Err(CmdError::new("update", "This copy of Biblion cannot update itself; download the new version from its page"));
    }
    let update = pending.0.lock().unwrap().take().ok_or_else(|| CmdError::new("update", "Look for a new version first"))?;
    save_backup(&app, &update.version);
    let mut done = 0u64;
    let result = update
        .download_and_install(
            |chunk, total| {
                done += chunk as u64;
                let _ = progress.send(Progress { done, total });
            },
            || {},
        )
        .await;
    if let Err(e) = result {
        // Kept, so trying again needs no new look.
        *pending.0.lock().unwrap() = Some(update);
        return Err(match e {
            tauri_plugin_updater::Error::Reqwest(_) => CmdError::new("offline", "The download was cut. Check the connection and try again."),
            tauri_plugin_updater::Error::PackageInstallFailed => CmdError::new("update", "The system did not install the new version. Without the password, Biblion stays as it is."),
            e => CmdError::new("update", format!("The new version was not installed: {e}")),
        });
    }
    Ok(())
}

#[tauri::command]
pub fn update_restart(app: AppHandle) {
    app.restart();
}

/// A copy of progress, notes and collections, in case the new version goes
/// wrong. Never stops the update.
fn save_backup(app: &AppHandle, version: &str) {
    let Some(state) = app.try_state::<AppState>() else { return };
    let settings = state.settings.lock().unwrap().clone();
    let dir = backup::auto_dir(state.data_dir());
    let result = backup::build(&state.lib, &settings)
        .map_err(std::io::Error::other)
        .and_then(|file| {
            std::fs::create_dir_all(&dir)?;
            backup::write(&file, &dir.join(format!("biblion-before-{version}.json")))
        });
    match result {
        Ok(b) => tracing::info!("backup before updating: {}", b.path),
        Err(e) => tracing::warn!("no backup before updating: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_install_says_how_it_updates() {
        assert_eq!(how(Some(BundleType::AppImage)), How::Itself);
        assert_eq!(how(Some(BundleType::Nsis)), How::Itself);
        assert_eq!(how(Some(BundleType::Deb)), How::Password);
        assert_eq!(how(Some(BundleType::Rpm)), How::Password);
        assert_eq!(how(None), How::Manual);
    }

    #[test]
    fn the_changelog_asked_is_in_the_user_language_and_exists() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        for lang in ["es", "es-MX", "en", ""] {
            assert!(root.join(changelog_file(lang)).is_file(), "{lang}");
        }
        assert!(changelog_file("es").ends_with(".es.md"));
        assert_eq!(changelog_file("en"), "CHANGELOG.md");
    }
}
