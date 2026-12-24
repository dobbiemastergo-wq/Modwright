use modwright_core::{
    Cover, Defaults, Error, Java, Launcher, MemoryAdvice, MemoryCheck, OwnPicture, Pack,
    PackSettings, PackSettingsPage, Result, graphics_cards,
};
use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::{App, local};

#[derive(Serialize)]
pub struct AppSettings {
    defaults: Defaults,
    memory: MemoryAdvice,
    /// The graphics cards in this PC.
    cards: Vec<String>,
}

#[tauri::command]
pub async fn app_settings(app: App<'_>) -> Result<AppSettings> {
    Ok(AppSettings {
        defaults: app.store.lock().await.defaults()?,
        memory: MemoryAdvice::for_this_pc(),
        cards: graphics_cards(),
    })
}

#[tauri::command]
pub async fn save_app_settings(app: App<'_>, defaults: Defaults) -> Result<()> {
    let store = app.store.lock().await;
    let before = store.defaults()?.windows_chooses_card;
    store.save_defaults(&defaults)?;
    if before != defaults.windows_chooses_card
        && let Ok(launcher) = Launcher::find()
    {
        launcher.choose_card(!defaults.windows_chooses_card)?;
    }
    Ok(())
}

/// Whether there is enough free memory to play this pack.
#[tauri::command]
pub async fn check_memory(app: App<'_>, id: String) -> Result<MemoryCheck> {
    app.store.lock().await.check_memory(&id)
}

#[tauri::command]
pub async fn pack_settings(app: App<'_>, id: String) -> Result<PackSettingsPage> {
    app.store.lock().await.settings(&id)
}

#[tauri::command]
pub async fn save_pack_settings(app: App<'_>, id: String, own: PackSettings) -> Result<()> {
    app.store.lock().await.save_settings(&id, &own)
}

#[tauri::command]
pub async fn rename_pack(app: App<'_>, id: String, name: String) -> Result<Pack> {
    app.store.lock().await.rename(&id, &name)
}

#[tauri::command]
pub async fn pack_picture(app: App<'_>, id: String) -> Result<Option<String>> {
    app.store.lock().await.picture(&id)
}

/// The picture that the modpack has on Modrinth, the first time this is asked.
#[tauri::command]
pub async fn own_picture(app: App<'_>, id: String) -> Result<Option<OwnPicture>> {
    let store = app.store.lock().await.clone();
    store.own_picture(&app.api, &id).await
}

#[tauri::command]
pub async fn set_pack_picture(
    app: App<'_>,
    id: String,
    picture: String,
    icon: String,
) -> Result<()> {
    app.store.lock().await.set_picture(&id, &picture, &icon)
}

#[tauri::command]
pub async fn pack_cover(app: App<'_>, id: String) -> Result<Option<Cover>> {
    app.store.lock().await.cover(&id)
}

#[tauri::command]
pub async fn set_pack_cover(app: App<'_>, id: String, cover: Cover, icon: String) -> Result<()> {
    app.store.lock().await.set_cover(&id, &cover, &icon)
}

#[tauri::command]
pub async fn remove_pack_picture(app: App<'_>, id: String) -> Result<()> {
    app.store.lock().await.remove_picture(&id)
}

/// Every Java on this PC.
#[tauri::command(async)]
pub fn list_javas() -> Vec<Java> {
    Launcher::find().map_or_else(|_| Vec::new(), |launcher| launcher.javas())
}

/// Returns nothing when the player closes the file picker.
#[tauri::command(async)]
pub fn choose_java(handle: AppHandle) -> Result<Option<Java>> {
    let picker = handle.dialog().file().add_filter("Java", &["exe"]);
    let Some(file) = picker.blocking_pick_file() else {
        return Ok(None);
    };
    let file = local(file)?;
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    if !["java.exe", "javaw.exe"].contains(&name.to_lowercase().as_str()) {
        return Err(Error::msg(
            "Choose java.exe or javaw.exe. It's in the bin folder of Java.",
        ));
    }
    Ok(Some(Java::at(&file)))
}
