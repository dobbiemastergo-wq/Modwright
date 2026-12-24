//! Commands for the servers a player has been on.

use modwright_core::{Destination, Launcher, RecentServer, Result, Server, open_launcher};

use tauri::ipc::Channel;

use crate::{App, Step};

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

/// Reading a lot of files takes a moment, and nothing else should wait for it.
pub async fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| modwright_core::Error::msg(format!("Couldn't read the pack: {e}")))?
}

/// Like `play`, but the game goes straight to the server. Returns the name of
/// the installation to pick in the official launcher.
#[tauri::command]
pub async fn join_server(
    app: App<'_>,
    id: String,
    name: String,
    address: String,
    progress: Channel<Step>,
) -> Result<String> {
    let work = async {
        let to = Destination::Server(address.parse()?);
        go(&app, &id, &name, &to).await
    };
    app.downloads.run(&progress, work).await
}

/// Opens the official launcher with an installation that goes straight to a
/// server or a world. Returns the name of that installation.
pub async fn go(app: &App<'_>, id: &str, name: &str, to: &Destination) -> Result<String> {
    let _turn = app.launcher.lock().await;
    let store = app.store.lock().await.clone();
    store.check_free(id)?;
    let picked = Launcher::find()?
        .add_joining(
            &app.api,
            &store.get(id)?,
            &store.game_folder(id)?,
            &store.launch_options(id)?,
            name,
            to,
        )
        .await?;
    open_launcher()?;
    Ok(picked)
}
