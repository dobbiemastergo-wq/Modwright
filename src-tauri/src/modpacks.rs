use modwright_core::{
    AppPack, Filter, Maker, MakerKind, ModpackContents, ModpackVersion, ModrinthApp, Pack, Result,
    SearchPage,
};
use tauri::{AppHandle, Manager, ipc::Channel};

use crate::{App, Step, game_settings, reporter};

#[tauri::command]
pub async fn search_modpacks(
    app: App<'_>,
    text: String,
    minecraft: Option<String>,
    filter: Filter,
    offset: u32,
) -> Result<SearchPage> {
    app.api
        .search_modpacks_with(&text, minecraft.as_deref(), &filter, offset)
        .await
}

#[tauri::command]
pub async fn install_modpack(
    app: App<'_>,
    project: String,
    minecraft: Option<String>,
    // The id of the one to install. Without it, that is the newest release.
    version: Option<String>,
    progress: Channel<Step>,
) -> Result<Pack> {
    let store = app.store.lock().await.clone();
    let report = reporter(progress.clone());
    let work = async {
        match &version {
            Some(version) => {
                store
                    .install_modpack_version(&app.api, version, &report)
                    .await
            }
            None => {
                store
                    .install_modpack(&app.api, &project, minecraft.as_deref(), &report)
                    .await
            }
        }
    };
    let pack = app.downloads.run(&progress, work).await?;
    game_settings::start(&*app.store.lock().await, &pack);
    Ok(pack)
}

#[tauri::command]
pub async fn modpack_versions(app: App<'_>, project: String) -> Result<Vec<ModpackVersion>> {
    app.api.modpack_versions(&project).await
}

#[tauri::command]
pub async fn modpack_contents(app: App<'_>, version: String) -> Result<ModpackContents> {
    app.api.modpack_contents(&version).await
}

#[tauri::command]
pub async fn maker(app: App<'_>, kind: MakerKind, name: String) -> Result<Maker> {
    app.api.maker(kind, &name).await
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
    let store = app.store.lock().await.clone();
    let report = reporter(progress.clone());
    let work = store.bring_over(&app.api, &source, &folder, &report);
    app.downloads.run(&progress, work).await
}

fn modrinth_app(handle: &AppHandle) -> Option<ModrinthApp> {
    let data = handle.path().data_dir().ok()?;
    Some(ModrinthApp::at(data.join("ModrinthApp")))
}
