//! Updating a whole modpack, and matching a pack with a friend's.

use modwright_core::{NewPack, NewerVersions, Result, WholeApplied, WholeChoices, WholeReport};
use serde::Deserialize;
use tauri::{AppHandle, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

use crate::{App, Step, local, reporter};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum From {
    Modrinth { version: String },
    Code { code: String },
    File,
}

#[tauri::command]
pub async fn newer_versions(app: App<'_>, id: String) -> Result<Option<NewerVersions>> {
    let store = app.store.lock().await.clone();
    store.newer_versions(&app.api, &id).await
}

/// Only reads the pack, so it doesn't keep the store locked while it downloads.
/// Returns nothing when the player closes the file picker.
#[tauri::command]
pub async fn check_whole(
    handle: AppHandle,
    app: App<'_>,
    id: String,
    from: From,
    progress: Channel<Step>,
) -> Result<Option<WholeReport>> {
    let new = match from {
        From::Modrinth { version } => NewPack::Modrinth(version),
        From::Code { code } => NewPack::Code(code),
        From::File => {
            let picker = handle.dialog().file().add_filter("Modpack", &["mrpack"]);
            match picker.blocking_pick_file() {
                Some(file) => NewPack::File(local(file)?),
                None => return Ok(None),
            }
        }
    };
    let store = app.store.lock().await.clone();
    let report = store
        .check_whole(&app.api, &id, new, &reporter(progress))
        .await?;
    Ok(Some(report))
}

#[tauri::command]
pub async fn compare_pack(
    app: App<'_>,
    id: String,
    code: String,
    progress: Channel<Step>,
) -> Result<WholeReport> {
    let store = app.store.lock().await.clone();
    store
        .compare(&app.api, &id, &code, &reporter(progress))
        .await
}

#[tauri::command]
pub async fn apply_whole(app: App<'_>, id: String, choices: WholeChoices) -> Result<WholeApplied> {
    app.store.lock().await.apply_whole(&id, choices)
}
