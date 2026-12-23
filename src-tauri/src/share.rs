use modwright_core::{Pack, Result, ShareCode, SharedPack};
use tauri::ipc::Channel;

use crate::{App, Step, game_settings, reporter};

#[tauri::command]
pub async fn share_pack(app: App<'_>, id: String) -> Result<ShareCode> {
    let store = app.store.lock().await;
    store.share(&app.api, &id).await
}

/// What a code would install, to show before anything is downloaded.
#[tauri::command]
pub async fn read_code(app: App<'_>, code: String) -> Result<SharedPack> {
    app.api.read_code(&code).await
}

#[tauri::command]
pub async fn install_shared(app: App<'_>, code: String, progress: Channel<Step>) -> Result<Pack> {
    let store = app.store.lock().await;
    let pack = store
        .install_shared(&app.api, &code, &reporter(progress))
        .await?;
    game_settings::start(&store, &pack);
    Ok(pack)
}
