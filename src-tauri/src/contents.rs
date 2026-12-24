//! The list of what is in a pack: the order of resource packs, the player's groups
//! of mods, and schematics.

use modwright_core::{Contents, CopyTarget, Result};

use crate::App;

#[tauri::command]
pub async fn contents(app: App<'_>, id: String) -> Result<Contents> {
    let store = app.store.lock().await.clone();
    store.contents(&id)
}

/// The one that wins comes first.
#[tauri::command]
pub async fn order_resource_packs(
    app: App<'_>,
    id: String,
    paths: Vec<String>,
) -> Result<Vec<String>> {
    app.store.lock().await.order_resource_packs(&id, &paths)
}

/// Makes a group of these mods, or changes the one called `old`.
#[tauri::command]
pub async fn save_mod_group(
    app: App<'_>,
    id: String,
    old: Option<String>,
    name: String,
    paths: Vec<String>,
) -> Result<()> {
    let store = app.store.lock().await;
    store.save_mod_group(&id, old.as_deref(), &name, &paths)
}

#[tauri::command]
pub async fn remove_schematic(app: App<'_>, id: String, path: String) -> Result<()> {
    app.store.lock().await.remove_schematic(&id, &path)
}

/// The other packs that a schematic can be copied to.
#[tauri::command]
pub async fn schematic_targets(app: App<'_>, id: String, path: String) -> Result<Vec<CopyTarget>> {
    let store = app.store.lock().await.clone();
    store.schematic_targets(&id, &path)
}

#[tauri::command]
pub async fn copy_schematic(app: App<'_>, id: String, path: String, to: String) -> Result<()> {
    app.store.lock().await.copy_schematic(&id, &path, &to)
}
