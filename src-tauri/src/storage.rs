use modwright_core::{Launcher, PackScreenshot, Result, StoredPack, UnusedVersion};

use crate::App;

/// Only reads, so it doesn't keep the store locked while it measures.
#[tauri::command]
pub async fn storage(app: App<'_>) -> Result<Vec<StoredPack>> {
    let store = app.store.lock().await.clone();
    store.storage()
}

#[tauri::command]
pub async fn delete_backups(app: App<'_>, id: String, backups: Vec<String>) -> Result<()> {
    app.store.lock().await.delete_backups(&id, &backups)
}

#[tauri::command]
pub async fn unused_versions(app: App<'_>) -> Result<Vec<UnusedVersion>> {
    let store = app.store.lock().await;
    Launcher::find()?.unused_versions(&store.list()?)
}

#[tauri::command]
pub async fn delete_versions(app: App<'_>, ids: Vec<String>) -> Result<()> {
    let store = app.store.lock().await;
    Launcher::find()?.delete_versions(&store.list()?, &ids)
}

#[tauri::command]
pub async fn all_screenshots(app: App<'_>) -> Result<Vec<PackScreenshot>> {
    app.store.lock().await.all_screenshots()
}
