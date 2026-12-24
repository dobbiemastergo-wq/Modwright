use modwright_core::{Launcher, PackScreenshot, Result, StoredPack, UnusedVersion};

use crate::App;

#[tauri::command]
pub async fn storage(app: App<'_>) -> Result<Vec<StoredPack>> {
    let store = app.store.lock().await.clone();
    store.storage()
}

#[tauri::command]
pub async fn delete_backups(app: App<'_>, id: String, backups: Vec<String>) -> Result<()> {
    let store = app.store.lock().await.claim(&id)?;
    store.delete_backups(&id, &backups)
}

#[tauri::command]
pub async fn unused_versions(app: App<'_>) -> Result<Vec<UnusedVersion>> {
    let store = app.store.lock().await.clone();
    Launcher::find()?.unused_versions(&store.list()?)
}

#[tauri::command]
pub async fn delete_versions(app: App<'_>, ids: Vec<String>) -> Result<()> {
    // Getting a pack ready to play may be adding one of these.
    let _turn = app.launcher.lock().await;
    let store = app.store.lock().await.clone();
    Launcher::find()?.delete_versions(&store.list()?, &ids)
}

#[tauri::command]
pub async fn all_screenshots(app: App<'_>) -> Result<Vec<PackScreenshot>> {
    let store = app.store.lock().await.clone();
    store.all_screenshots()
}
