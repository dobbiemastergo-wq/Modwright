//! What Packyard adds to Windows itself: shortcuts to packs, and opening pack
//! files. The uninstaller takes it all away again.

use modwright_core::{Desktop, Error, Result};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::App;

/// Without the app and its window. Nobody is there to read what goes wrong.
pub fn clean_up() {
    let _ = Desktop::find().and_then(|desktop| desktop.remove_all());
    #[cfg(windows)]
    let _ = modwright_core::FileType::default().clean_up();
}

/// Not while developing, because that program is gone after the next build.
pub fn offer_to_open_packs() {
    #[cfg(all(windows, not(debug_assertions)))]
    if let Ok(program) = std::env::current_exe() {
        // Packs can always be imported in the app itself.
        let _ = modwright_core::FileType::default().offer(&program);
    }
}

#[tauri::command(async)]
pub fn has_shortcut(id: String) -> bool {
    Desktop::find().is_ok_and(|desktop| desktop.has(&id))
}

#[tauri::command]
pub async fn add_shortcut(app: App<'_>, id: String) -> Result<()> {
    let pack = app.store.lock().await.get(&id)?;
    Desktop::find()?.add(&std::env::current_exe()?, &pack)
}

#[tauri::command(async)]
pub fn remove_shortcut(id: String) -> Result<()> {
    Desktop::find()?.remove(&id)
}

/// Whether double-clicking a pack file opens it in Packyard.
#[tauri::command(async)]
pub fn opens_pack_files() -> bool {
    #[cfg(windows)]
    return modwright_core::FileType::default().is_ours();
    #[cfg(not(windows))]
    false
}

/// False if the player has to choose it in the Windows settings, which then open.
#[tauri::command(async)]
pub fn open_pack_files(handle: AppHandle) -> Result<bool> {
    #[cfg(windows)]
    let done = modwright_core::FileType::default().take()?;
    #[cfg(not(windows))]
    let done = false;
    if !done {
        handle
            .opener()
            .open_url("ms-settings:defaultapps", None::<&str>)
            .map_err(|e| Error::msg(format!("Couldn't open the Windows settings: {e}")))?;
    }
    Ok(done)
}
