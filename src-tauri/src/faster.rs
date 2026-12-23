use modwright_core::{Applied, Faster, Result};
use tauri::ipc::Channel;

use crate::{App, Step, reporter};

/// Only reads the pack, so it doesn't keep the store locked while it downloads.
/// Adding the mods fails if the pack was changed in the meantime.
#[tauri::command]
pub async fn faster_mods(app: App<'_>, id: String, progress: Channel<Step>) -> Result<Faster> {
    let store = app.store.lock().await.clone();
    store.faster_mods(&app.api, &id, &reporter(progress)).await
}

#[tauri::command]
pub async fn add_faster_mods(app: App<'_>, id: String, keys: Vec<String>) -> Result<Applied> {
    app.store.lock().await.add_faster_mods(&id, &keys)
}
