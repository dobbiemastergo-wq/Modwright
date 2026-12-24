//! Files that the player adds to a pack from their own PC.

use std::path::PathBuf;

use modwright_core::{AddedFiles, Listed, Result};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::{App, local};

/// Lists files that were put in the pack's folders. Returns nothing if there are
/// none. The store is only locked for the last step, because looking files up
/// takes long without internet.
#[tauri::command]
pub async fn find_by_hand(app: App<'_>, id: String) -> Result<Option<Listed>> {
    let store = app.store.lock().await.clone();
    match store.find_by_hand(&app.api, &id).await? {
        Some(found) => app.store.lock().await.list_by_hand(&id, found),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn add_files(app: App<'_>, id: String, files: Vec<PathBuf>) -> Result<AddedFiles> {
    let store = app.store.lock().await.claim(&id)?;
    store.add_files(&app.api, &id, &files).await
}

/// Returns nothing when the player closes the file picker.
#[tauri::command]
pub async fn choose_files(
    handle: AppHandle,
    app: App<'_>,
    id: String,
) -> Result<Option<AddedFiles>> {
    let picker = handle.dialog().file().add_filter(
        "Mods, resource packs, shaders and schematics",
        &["jar", "zip", "litematic", "schem", "schematic", "nbt"],
    );
    let Some(files) = picker.blocking_pick_files() else {
        return Ok(None);
    };
    let files: Result<Vec<PathBuf>> = files.into_iter().map(local).collect();
    let store = app.store.lock().await.claim(&id)?;
    Ok(Some(store.add_files(&app.api, &id, &files?).await?))
}
