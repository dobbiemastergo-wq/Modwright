//! Commands for finding the mod that breaks a pack.

use std::time::Duration;

use modwright_core::{Answer, Pack, Result, Search};

use crate::App;

#[tauri::command]
pub async fn current_search(app: App<'_>, id: String) -> Result<Option<Search>> {
    let store = app.store.lock().await.clone();
    loop {
        let search = store.search(&id)?;
        if search.is_none() || store.check_free(&id).is_ok() {
            return Ok(search);
        }
        // The next try is still being made ready.
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

#[tauri::command]
pub async fn start_search(app: App<'_>, id: String, world: Option<String>) -> Result<Search> {
    let store = app.store.lock().await.claim(&id)?;
    store.start_search(&id, world)
}

#[tauri::command]
pub async fn answer_search(app: App<'_>, id: String, answer: Answer) -> Result<Search> {
    let store = app.store.lock().await.claim(&id)?;
    store.answer_search(&id, answer)
}

#[tauri::command]
pub async fn undo_answer(app: App<'_>, id: String) -> Result<Search> {
    let store = app.store.lock().await.claim(&id)?;
    store.undo_answer(&id)
}

#[tauri::command]
pub async fn resume_search(app: App<'_>, id: String) -> Result<Search> {
    let store = app.store.lock().await.claim(&id)?;
    store.resume_search(&id)
}

#[tauri::command]
pub async fn end_search(app: App<'_>, id: String, switch_off: bool) -> Result<Pack> {
    let store = app.store.lock().await.claim(&id)?;
    store.end_search(&id, switch_off)
}
