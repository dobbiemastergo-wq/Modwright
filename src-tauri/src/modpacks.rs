use modwright_core::{AppPack, ModrinthApp, Pack, Result, SearchPage};
use tauri::{AppHandle, Manager, ipc::Channel};

use crate::{App, Step, game_settings, reporter};

#[tauri::command]
pub async fn search_modpacks(
    app: App<'_>,
    text: String,
    minecraft: Option<String>,
    offset: u32,
) -> Result<SearchPage> {
    app.api
        .search_modpacks(&text, minecraft.as_deref(), offset)
        .await
}

#[tauri::command]
pub async fn install_modpack(
    app: App<'_>,
    project: String,
    minecraft: Option<String>,
    progress: Channel<Step>,
) -> Result<Pack> {
    let store = app.store.lock().await;
    let pack = store
        .install_modpack(
            &app.api,
            &project,
            minecraft.as_deref(),
            &reporter(progress),
        )
        .await?;
    game_settings::start(&store, &pack);
    Ok(pack)
}

/// The packs in the Modrinth App, if it is on this PC.
#[tauri::command(async)]
pub fn modrinth_app_packs(handle: AppHandle) -> Result<Vec<AppPack>> {
    modrinth_app(&handle).map_or(Ok(Vec::new()), |app| app.packs())
}

#[tauri::command]
pub async fn bring_over(
    handle: AppHandle,
    app: App<'_>,
    folder: String,
    progress: Channel<Step>,
) -> Result<Pack> {
    let source = modrinth_app(&handle)
        .ok_or_else(|| modwright_core::Error::msg("Couldn't find the Modrinth App on this PC"))?;
    let store = app.store.lock().await;
    store
        .bring_over(&app.api, &source, &folder, &reporter(progress))
        .await
}

fn modrinth_app(handle: &AppHandle) -> Option<ModrinthApp> {
    let data = handle.path().data_dir().ok()?;
    Some(ModrinthApp::at(data.join("ModrinthApp")))
}
