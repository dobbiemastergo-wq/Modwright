use modwright_core::{Applied, Faster, Result, Store};
use tauri::ipc::Channel;

use crate::{App, Step, reporter};

/// Changes nothing in the pack.
/// Adding the mods fails if the pack was changed in the meantime.
#[tauri::command]
pub async fn faster_mods(app: App<'_>, id: String, progress: Channel<Step>) -> Result<Faster> {
    let store = app.store.lock().await.clone();
    let report = reporter(progress.clone());
    let work = store.faster_mods(&app.api, &id, &report);
    app.downloads.run(&progress, work).await
}

#[tauri::command]
pub async fn add_faster_mods(
    app: App<'_>,
    id: String,
    keys: Vec<String>,
    progress: Channel<Step>,
) -> Result<Applied> {
    let store = app.store.lock().await.claim(&id)?;
    let work = move |store: &Store| store.add_faster_mods(&id, &keys);
    app.downloads.change(&progress, store, work).await
}
