//! Choosing where the packs are kept.

use std::path::PathBuf;

use modwright_core::{NewPlace, Result};
use serde::Serialize;
use tauri::{AppHandle, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

use crate::{App, Step, local, reporter};

#[derive(Serialize)]
pub struct Place {
    folder: PathBuf,
    /// It is the folder that Packyard uses when nothing else was chosen.
    usual: bool,
    /// The folder isn't there now, such as when its drive isn't connected.
    away: bool,
}

#[tauri::command]
pub async fn packs_folder(app: App<'_>) -> Result<Place> {
    let store = app.store.lock().await;
    Ok(Place {
        folder: app.folder.folder(),
        usual: app.folder.is_usual(),
        away: store.is_away(),
    })
}

/// Nothing when the player closed the window.
#[tauri::command(async)]
pub fn choose_packs_folder(handle: AppHandle, app: App<'_>) -> Result<Option<NewPlace>> {
    let picker = handle.dialog().file().set_title("Where to keep your packs");
    let Some(chosen) = picker.blocking_pick_folder() else {
        return Ok(None);
    };
    app.folder.check(&local(chosen)?).map(Some)
}

#[tauri::command(async)]
pub fn usual_packs_folder(app: App<'_>) -> Result<NewPlace> {
    app.folder.check_usual()
}

/// Everything that changes a pack has to wait for this.
#[tauri::command]
pub async fn move_packs(app: App<'_>, folder: PathBuf, progress: Channel<Step>) -> Result<()> {
    let store = {
        // Getting a pack ready to play may have begun before this.
        let _turn = app.launcher.lock().await;
        app.store.lock().await.claim_all()?
    };
    let place = app.folder.clone();
    let before = place.folder();
    let report = reporter(progress.clone());
    let work = move |store: &_| place.move_to(store, &folder, &report);
    let moved = app.downloads.change(&progress, store, work).await;
    let mut store = app.store.lock().await;
    if app.folder.folder() != before {
        *store = app.folder.open()?;
    }
    moved
}
