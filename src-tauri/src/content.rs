//! Finding, adding, switching and choosing the files in a pack.

use modwright_core::{
    AddOutcome, Applied, Error, Filter, Kind, Loader, Pack, ProjectPage, Result, SearchPage,
    ShaderMod, Switched, Update, VersionChoice, Wanted,
};
use tauri::{AppHandle, Url, ipc::Channel};
use tauri_plugin_opener::OpenerExt;

use crate::{App, Step, reporter};

#[tauri::command]
pub async fn search_content(
    app: App<'_>,
    kind: Kind,
    text: String,
    minecraft: String,
    loader: Loader,
    filter: Filter,
    offset: u32,
) -> Result<SearchPage> {
    app.api
        .search_with(kind, &text, (&minecraft, loader), &filter, offset)
        .await
}

#[tauri::command]
pub async fn add_content(
    app: App<'_>,
    id: String,
    kind: Kind,
    project: String,
    version: Option<String>,
    with_shader_mod: bool,
    progress: Channel<Step>,
) -> Result<AddOutcome> {
    let store = app.store.lock().await;
    let progress = reporter(progress);
    let wanted = Wanted {
        version,
        ..Wanted::new(kind, &project)
    };
    store
        .add_version(&app.api, &id, wanted, with_shader_mod, &progress)
        .await
}

/// Only reads the pack, so it doesn't keep the store locked while it waits.
#[tauri::command]
pub async fn shader_mod(app: App<'_>, id: String) -> Result<ShaderMod> {
    let store = app.store.lock().await.clone();
    store.shader_mod(&app.api, &id).await
}

#[tauri::command]
pub async fn switch_files(
    app: App<'_>,
    id: String,
    paths: Vec<String>,
    on: bool,
) -> Result<Switched> {
    app.store.lock().await.switch(&id, &paths, on)
}

#[tauri::command]
pub async fn project_page(app: App<'_>, project: String) -> Result<ProjectPage> {
    app.api.project_page(&project).await
}

#[tauri::command]
pub async fn version_choices(
    app: App<'_>,
    project: String,
    kind: Kind,
    minecraft: String,
    loader: Loader,
) -> Result<Vec<VersionChoice>> {
    app.api
        .version_choices(&project, kind, &minecraft, loader)
        .await
}

/// Only reads the pack, so it doesn't keep the store locked while it downloads.
#[tauri::command]
pub async fn check_version(
    app: App<'_>,
    id: String,
    path: String,
    version: String,
    progress: Channel<Step>,
) -> Result<Update> {
    let store = app.store.lock().await.clone();
    store
        .check_version(&app.api, &id, &path, &version, &reporter(progress))
        .await
}

#[tauri::command]
pub async fn apply_version(app: App<'_>, id: String, path: String) -> Result<Applied> {
    app.store.lock().await.apply_version(&id, &path)
}

#[tauri::command]
pub async fn pin_file(app: App<'_>, id: String, path: String, pinned: bool) -> Result<Pack> {
    app.store.lock().await.pin(&id, &path, pinned)
}

/// Opens a link from a description in the browser. Those are written by anyone, so
/// nothing but a website is opened.
#[tauri::command]
pub async fn open_link(handle: AppHandle, url: String) -> Result<()> {
    let link = Url::parse(&url).ok();
    let link = link.filter(|u| matches!(u.scheme(), "https" | "http"));
    let link = link.ok_or_else(|| Error::msg("That link doesn't go to a website"))?;
    handle
        .opener()
        .open_url(link, None::<&str>)
        .map_err(|e| Error::msg(format!("Couldn't open your browser: {e}")))
}
