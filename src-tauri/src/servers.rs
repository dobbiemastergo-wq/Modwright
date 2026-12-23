//! Commands for the servers a player has been on.

use modwright_core::{Launcher, RecentServer, Result, Server, open_launcher};

use crate::App;

#[tauri::command]
pub async fn list_servers(app: App<'_>, id: String) -> Result<Vec<Server>> {
    let store = app.store.lock().await.clone();
    in_background(move || store.servers(&id)).await
}

#[tauri::command]
pub async fn recent_servers(app: App<'_>) -> Result<Vec<RecentServer>> {
    let store = app.store.lock().await.clone();
    in_background(move || store.recent_servers()).await
}

/// Reading a lot of logs takes a moment, and nothing else should wait for it.
async fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| modwright_core::Error::msg(format!("Couldn't read the servers: {e}")))?
}

/// Like `play`, but the game goes straight to the server. Returns the name of
/// the installation to pick in the official launcher.
#[tauri::command]
pub async fn join_server(
    app: App<'_>,
    id: String,
    name: String,
    address: String,
) -> Result<String> {
    let store = app.store.lock().await;
    let pack = store.get(&id)?;
    let picked = Launcher::find()?
        .add_joining(
            &app.api,
            &pack,
            &store.game_folder(&id)?,
            &store.launch_options(&id)?,
            &name,
            &address.parse()?,
        )
        .await?;
    open_launcher()?;
    Ok(picked)
}
