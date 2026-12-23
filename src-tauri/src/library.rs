use std::collections::BTreeMap;

use modwright_core::{Pack, PackInfo, Result, Waiting};
use tauri::ipc::Channel;

use crate::{App, Step, reporter};

#[tauri::command]
pub async fn library(app: App<'_>) -> Result<BTreeMap<String, PackInfo>> {
    app.store.lock().await.library()
}

#[tauri::command]
pub async fn set_group(app: App<'_>, id: String, group: Option<String>) -> Result<()> {
    app.store.lock().await.set_group(&id, group.as_deref())
}

#[tauri::command]
pub async fn copy_pack(
    app: App<'_>,
    id: String,
    name: String,
    worlds: bool,
    progress: Channel<Step>,
) -> Result<Pack> {
    let store = app.store.lock().await;
    store
        .copy_pack(&id, &name, worlds, &reporter(progress))
        .await
}

/// Only reads the pack, so it doesn't keep the store locked while it waits.
#[tauri::command]
pub async fn waiting_updates(app: App<'_>, id: String) -> Result<Waiting> {
    let store = app.store.lock().await.clone();
    store.waiting_updates(&app.api, &id).await
}
