use modwright_core::{Applied, LastRun, Pack, Result, Snapshot, UpdateReport};
use tauri::ipc::Channel;

use crate::{App, Step, reporter};

/// Only reads the pack, so it doesn't keep the store locked while it downloads.
/// Applying the updates fails if the pack was changed in the meantime.
#[tauri::command]
pub async fn check_updates(
    app: App<'_>,
    id: String,
    progress: Channel<Step>,
) -> Result<UpdateReport> {
    let store = app.store.lock().await.clone();
    store
        .check_updates(&app.api, &id, &reporter(progress))
        .await
}

#[tauri::command]
pub async fn apply_updates(app: App<'_>, id: String, keys: Vec<String>) -> Result<Applied> {
    app.store.lock().await.apply_updates(&id, &keys)
}

/// Nothing if the pack wasn't updated, or something else changed since.
#[tauri::command]
pub async fn last_run(app: App<'_>, id: String) -> Result<Option<LastRun>> {
    app.store.lock().await.last_run(&id)
}

#[tauri::command]
pub async fn list_backups(app: App<'_>, id: String) -> Result<Vec<Snapshot>> {
    app.store.lock().await.backups(&id)
}

#[tauri::command]
pub async fn back_up(app: App<'_>, id: String) -> Result<Snapshot> {
    app.store.lock().await.back_up(&id)
}

#[tauri::command]
pub async fn restore_backup(
    app: App<'_>,
    id: String,
    backup: String,
    worlds: bool,
) -> Result<Pack> {
    app.store.lock().await.restore(&id, &backup, worlds)
}
