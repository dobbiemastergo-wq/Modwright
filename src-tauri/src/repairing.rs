//! Finding files of a pack that are damaged or gone, and putting them back.

use modwright_core::{Error, Pack, Repaired, Result};
use tauri::{AppHandle, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

use crate::{App, Step, local, reporter};

#[tauri::command]
pub async fn repair_pack(app: App<'_>, id: String, progress: Channel<Step>) -> Result<Repaired> {
    // Nothing may change the pack in between, and playing has to wait.
    let store = app.store.lock().await.claim(&id)?;
    let report = reporter(progress.clone());
    let work = async {
        let (looking, pack, steps) = (store.clone(), id.clone(), reporter(progress.clone()));
        // Only reads, so it may finish by itself after it was stopped.
        let check = move || looking.check_files(&pack, &steps);
        let broken = tauri::async_runtime::spawn_blocking(check)
            .await
            .map_err(|e| Error::msg(format!("Something went wrong in the app itself: {e}")))??;
        store.repair_files(&app.api, &id, broken, &report).await
    };
    app.downloads.run(&progress, work).await
}

/// Lets the player choose the file that should be there. Returns nothing when
/// they close the file picker.
#[tauri::command]
pub async fn replace_file(
    handle: AppHandle,
    app: App<'_>,
    id: String,
    path: String,
) -> Result<Option<Pack>> {
    let picker = handle
        .dialog()
        .file()
        .add_filter("Mods, resource packs and shaders", &["jar", "zip"]);
    let Some(file) = picker.blocking_pick_file() else {
        return Ok(None);
    };
    let store = app.store.lock().await.claim(&id)?;
    let file = local(file)?;
    store
        .replace_file(&app.api, &id, &path, &file)
        .await
        .map(Some)
}
