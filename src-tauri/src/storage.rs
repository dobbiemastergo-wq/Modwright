use modwright_core::{Launcher, PackScreenshot, Result, Store, StoredPack, UnusedVersion};

use crate::App;

/// Makes backups from before Packyard kept a mod only once smaller, while the
/// player goes on.
pub fn tidy(store: &Store) {
    let store = store.clone();
    // If it fails the backups are still fine, and the next start tries it again.
    std::thread::spawn(move || drop(store.store_once()));
}

#[tauri::command]
pub async fn storage(app: App<'_>) -> Result<Vec<StoredPack>> {
    let store = app.store.lock().await.clone();
    store.storage()
}

#[tauri::command]
pub async fn pack_storage(app: App<'_>, id: String) -> Result<StoredPack> {
    let store = app.store.lock().await.clone();
    store.pack_storage(&id)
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
