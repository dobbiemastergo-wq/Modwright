use modwright_core::{Error, Result, ServerPack};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::Mutex;

use crate::{App, local};

/// The server that was made last.
#[derive(Default)]
pub struct LastServer(Mutex<Option<std::path::PathBuf>>);

/// Returns nothing when the player closes the file picker.
#[tauri::command]
pub async fn make_server(
    handle: AppHandle,
    app: App<'_>,
    last: State<'_, LastServer>,
    id: String,
    extras: Option<Vec<String>>,
    host: bool,
) -> Result<Option<ServerPack>> {
    let name = app.store.lock().await.get(&id)?.name;
    let legal: String = name
        .chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '-' } else { c })
        .collect();
    let picker = handle
        .dialog()
        .file()
        .add_filter("Minecraft server", &["zip"])
        .set_file_name(format!("{legal} server.zip"));
    let Some(file) = picker.blocking_save_file() else {
        return Ok(None);
    };
    let file = local(file)?;
    // Nothing may change the pack while its files are read.
    let store = app.store.lock().await.claim(&id)?;
    let made = store
        .make_server(&app.api, &id, extras.as_deref(), host, &file)
        .await?;
    *last.0.lock().await = Some(file);
    Ok(Some(made))
}

#[tauri::command]
pub async fn show_server(handle: AppHandle, last: State<'_, LastServer>) -> Result<()> {
    let file = last.0.lock().await.clone();
    let file = file.ok_or_else(|| Error::msg("Make a server first"))?;
    handle
        .opener()
        .reveal_item_in_dir(file)
        .map_err(|e| Error::msg(format!("Couldn't show the file: {e}")))
}
