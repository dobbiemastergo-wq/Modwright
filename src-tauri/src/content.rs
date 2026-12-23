//! Finding, adding and switching the files in a pack.

use modwright_core::{AddOutcome, Kind, Loader, Result, SearchPage, ShaderMod, Switched};
use tauri::ipc::Channel;

use crate::{App, Step, reporter};

#[tauri::command]
pub async fn search_content(
    app: App<'_>,
    kind: Kind,
    text: String,
    minecraft: String,
    loader: Loader,
    offset: u32,
) -> Result<SearchPage> {
    app.api
        .search(kind, &text, &minecraft, loader, offset)
        .await
}

#[tauri::command]
pub async fn add_content(
    app: App<'_>,
    id: String,
    kind: Kind,
    project: String,
    with_shader_mod: bool,
    progress: Channel<Step>,
) -> Result<AddOutcome> {
    let store = app.store.lock().await;
    let progress = reporter(progress);
    store
        .add(&app.api, &id, kind, &project, with_shader_mod, &progress)
        .await
}

/// Only reads the pack, so it doesn't keep the store locked while it waits.
#[tauri::command]
pub async fn shader_mod(app: App<'_>, id: String) -> Result<ShaderMod> {
    let store = app.store.lock().await.clone();
    store.shader_mod(&app.api, &id).await
}

#[tauri::command]
pub async fn switch_files(
    app: App<'_>,
    id: String,
    paths: Vec<String>,
    on: bool,
) -> Result<Switched> {
    app.store.lock().await.switch(&id, &paths, on)
}
