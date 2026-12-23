use modwright_core::{Applied, Loader, MoveReport, Pack, Result};
use tauri::ipc::Channel;

use crate::{App, Step, reporter};

/// Only reads the pack, so it doesn't keep the store locked while it downloads.
/// Moving fails if the pack was changed in the meantime.
#[tauri::command]
pub async fn check_move(
    app: App<'_>,
    id: String,
    minecraft: String,
    loader: Loader,
    progress: Channel<Step>,
) -> Result<MoveReport> {
    let store = app.store.lock().await.clone();
    store
        .check_move(&app.api, &id, &minecraft, loader, &reporter(progress))
        .await
}

#[tauri::command]
pub async fn move_pack(
    app: App<'_>,
    id: String,
    minecraft: String,
    loader: Loader,
) -> Result<Applied> {
    let store = app.store.lock().await;
    store.move_pack(&id, &minecraft, loader)
}

#[tauri::command]
pub async fn move_copy(
    app: App<'_>,
    id: String,
    minecraft: String,
    loader: Loader,
    name: String,
    worlds: bool,
    progress: Channel<Step>,
) -> Result<Pack> {
    let store = app.store.lock().await;
    let target = (minecraft.as_str(), loader);
    store
        .move_copy(&id, target, &name, worlds, &reporter(progress))
        .await
}
