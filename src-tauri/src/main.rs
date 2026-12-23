// Don't open a console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_update;
mod modpacks;
mod pack_files;
mod share;
mod skins;
mod updates;

use modwright_core::{
    AddOutcome, Api, Endpoints, Error, Launcher, Loader, Pack, PackList, Result, SearchPage, Store,
    open_launcher,
};
use serde::Serialize;
use skins::Skins;
use tauri::{Manager, State, ipc::Channel};
use tauri_plugin_dialog::FilePath;
use tokio::sync::Mutex;

struct Modwright {
    api: Api,
    /// Locked for the whole of any change, so two changes can't overlap.
    store: Mutex<Store>,
}

type App<'a> = State<'a, Modwright>;

#[derive(Clone, Serialize)]
struct Step {
    done: usize,
    total: usize,
}

fn reporter(channel: Channel<Step>) -> impl Fn(usize, usize) + Send + Sync {
    // If the window is gone there is nobody left to tell.
    move |done, total| drop(channel.send(Step { done, total }))
}

#[tauri::command]
async fn list_packs(app: App<'_>) -> Result<PackList> {
    app.store.lock().await.list()
}

#[tauri::command]
async fn minecraft_versions(app: App<'_>) -> Result<Vec<String>> {
    app.api.minecraft_versions().await
}

#[tauri::command]
async fn create_pack(
    app: App<'_>,
    name: String,
    minecraft: String,
    loader: Loader,
) -> Result<Pack> {
    let store = app.store.lock().await;
    store.create(&app.api, &name, &minecraft, loader).await
}

#[tauri::command]
async fn delete_pack(app: App<'_>, id: String) -> Result<()> {
    app.store.lock().await.delete(&id)?;
    // The pack is gone either way. A leftover entry in the official launcher is
    // harmless, and the player can delete it there.
    let _ = Launcher::find().and_then(|launcher| launcher.remove(&id));
    Ok(())
}

/// Adds the pack to the official Minecraft Launcher and opens it.
#[tauri::command]
async fn play(app: App<'_>, id: String) -> Result<()> {
    let store = app.store.lock().await;
    let launcher = Launcher::find()?;
    launcher
        .add(&app.api, &store.get(&id)?, &store.game_folder(&id)?)
        .await?;
    open_launcher()
}

#[tauri::command]
async fn search_mods(
    app: App<'_>,
    text: String,
    minecraft: String,
    loader: Loader,
    offset: u32,
) -> Result<SearchPage> {
    app.api.search_mods(&text, &minecraft, loader, offset).await
}

#[tauri::command]
async fn add_mod(
    app: App<'_>,
    id: String,
    project: String,
    progress: Channel<Step>,
) -> Result<AddOutcome> {
    let store = app.store.lock().await;
    store
        .add_mod(&app.api, &id, &project, &reporter(progress))
        .await
}

#[tauri::command]
async fn remove_file(app: App<'_>, id: String, path: String) -> Result<Pack> {
    app.store.lock().await.remove_file(&id, &path)
}

/// Whether the official launcher is in the way of playing, and may be closed.
#[tauri::command(async)]
fn can_close_launcher() -> bool {
    modwright_core::can_close_launcher()
}

#[tauri::command]
async fn close_launcher() -> Result<()> {
    modwright_core::close_launcher().await
}

/// Ids of the packs whose game is running.
#[tauri::command(async)]
fn playing() -> Vec<String> {
    modwright_core::playing()
}

#[tauri::command]
async fn stop(id: String) -> Result<()> {
    modwright_core::stop(&id).await
}

pub(crate) fn local(file: FilePath) -> Result<std::path::PathBuf> {
    file.into_path()
        .map_err(|_| Error::msg("Choose a file on this PC"))
}

fn main() {
    tauri::Builder::default()
        // Has to come first. A second Modwright would delete the unfinished work of
        // this one, so opening it again shows this window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(app_update::AppUpdate::default())
        .setup(|app| {
            // Not in AppData: Windows can redirect what Microsoft Store apps, such
            // as the official launcher, write there.
            let data = app.path().home_dir()?.join("Modwright");
            app.manage(Skins::open(data.join("skins"))?);
            app.manage(Modwright {
                api: Api::new(Endpoints::default())?,
                store: Mutex::new(Store::open(data.join("packs"))?),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_packs,
            minecraft_versions,
            create_pack,
            delete_pack,
            play,
            can_close_launcher,
            close_launcher,
            playing,
            stop,
            search_mods,
            add_mod,
            remove_file,
            pack_files::import_pack,
            pack_files::export_pack,
            pack_files::missing_files,
            pack_files::skip_missing,
            pack_files::open_missing,
            pack_files::collect_downloads,
            pack_files::choose_download,
            updates::check_updates,
            updates::apply_updates,
            updates::last_run,
            updates::list_backups,
            updates::back_up,
            updates::restore_backup,
            skins::list_skins,
            skins::save_skin,
            skins::delete_skin,
            skins::player_skin,
            skins::export_skin,
            skins::show_exported_skin,
            skins::open_skin_site,
            modpacks::search_modpacks,
            modpacks::install_modpack,
            modpacks::modrinth_app_packs,
            modpacks::bring_over,
            share::share_pack,
            share::read_code,
            share::install_shared,
            app_update::find_app_update,
            app_update::install_app_update,
        ])
        .run(tauri::generate_context!())
        .expect("Modwright couldn't start");
}
