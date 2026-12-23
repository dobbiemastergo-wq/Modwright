//! Updating Modwright itself. Pack and mod updates are something else.

use std::time::Duration;

use modwright_core::{Error, Result};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Config, Update, UpdaterExt};
use tokio::sync::Mutex;

use crate::App;

/// The newest version, downloaded and with its signature checked.
#[derive(Default)]
pub struct AppUpdate(Mutex<Option<(Update, Vec<u8>)>>);

#[derive(Serialize)]
pub struct NewVersion {
    version: String,
    notes: Option<String>,
}

impl From<&Update> for NewVersion {
    fn from(update: &Update) -> Self {
        Self {
            version: update.version.clone(),
            notes: update.body.clone().filter(|notes| !notes.is_empty()),
        }
    }
}

/// Looks for a newer Modwright and downloads it, so that installing is quick.
/// Returns nothing when this is the newest version.
#[tauri::command]
pub async fn find_app_update(
    handle: AppHandle,
    ready: State<'_, AppUpdate>,
) -> Result<Option<NewVersion>> {
    if !enabled(&handle) {
        return Ok(None);
    }
    let failed = |e| Error::msg(format!("Couldn't check for a new Modwright: {e}"));
    let updater = handle
        .updater_builder()
        // Not `timeout`, which would also cut off a slow download that is going fine.
        .configure_client(|client| {
            client
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(30))
        })
        .build()
        .map_err(failed)?;
    let Some(update) = updater.check().await.map_err(failed)? else {
        return Ok(None);
    };
    let found = NewVersion::from(&update);
    let have = ready
        .0
        .lock()
        .await
        .as_ref()
        .map(|(u, _)| u.version.clone());
    if have.as_ref() != Some(&update.version) {
        let installer = update.download(|_, _| {}, || {}).await.map_err(failed)?;
        *ready.0.lock().await = Some((update, installer));
    }
    Ok(Some(found))
}

/// Closes Modwright, installs the new version and opens it again. Only returns
/// if that failed.
#[tauri::command]
pub async fn install_app_update(app: App<'_>, ready: State<'_, AppUpdate>) -> Result<()> {
    let ready = ready.0.lock().await;
    let (update, installer) = ready
        .as_ref()
        .ok_or_else(|| Error::msg("There is no new version to install"))?;
    // Wait for any change to a pack to finish, because this ends the program.
    let _store = app.store.lock().await;
    update
        .install(installer)
        .map_err(|e| Error::msg(format!("Couldn't install the new version: {e}")))
}

/// Not while developing, and not in a build without a key to check updates with.
fn enabled(handle: &AppHandle) -> bool {
    let config = handle.config().plugins.0.get("updater").cloned();
    !cfg!(debug_assertions)
        && config
            .and_then(|config| serde_json::from_value::<Config>(config).ok())
            .is_some_and(|config| !config.pubkey.is_empty())
}
