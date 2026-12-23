//! Trying mods out, and what to know before a file is removed.

use modwright_core::{AddOutcome, Pack, Removal, Result, Trial};
use tauri::ipc::Channel;

use crate::{App, Step, reporter};

#[tauri::command]
pub async fn try_mod(
    app: App<'_>,
    id: String,
    project: String,
    progress: Channel<Step>,
) -> Result<AddOutcome> {
    let store = app.store.lock().await;
    let progress = reporter(progress);
    store.try_mod(&app.api, &id, &project, &progress).await
}

/// The mods on trial in all packs.
#[tauri::command]
pub async fn list_trials(app: App<'_>) -> Result<Vec<Trial>> {
    app.store.lock().await.trials()
}

#[tauri::command]
pub async fn keep_mod(app: App<'_>, id: String, project: String) -> Result<()> {
    app.store.lock().await.keep_mod(&id, &project)
}

#[tauri::command]
pub async fn check_removal(app: App<'_>, id: String, path: String) -> Result<Removal> {
    app.store.lock().await.check_removal(&id, &path)
}

/// Makes a backup of these worlds first.
#[tauri::command]
pub async fn remove_files(
    app: App<'_>,
    id: String,
    paths: Vec<String>,
    worlds: Vec<String>,
) -> Result<Pack> {
    app.store.lock().await.remove_files(&id, &paths, &worlds)
}
