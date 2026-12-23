//! Commands for finding the mod that breaks a pack.

use modwright_core::{Answer, Pack, Result, Search};

use crate::App;

#[tauri::command]
pub async fn current_search(app: App<'_>, id: String) -> Result<Option<Search>> {
    app.store.lock().await.search(&id)
}

#[tauri::command]
pub async fn start_search(app: App<'_>, id: String, world: Option<String>) -> Result<Search> {
    app.store.lock().await.start_search(&id, world)
}

#[tauri::command]
pub async fn answer_search(app: App<'_>, id: String, answer: Answer) -> Result<Search> {
    app.store.lock().await.answer_search(&id, answer)
}

#[tauri::command]
pub async fn undo_answer(app: App<'_>, id: String) -> Result<Search> {
    app.store.lock().await.undo_answer(&id)
}

#[tauri::command]
pub async fn resume_search(app: App<'_>, id: String) -> Result<Search> {
    app.store.lock().await.resume_search(&id)
}

#[tauri::command]
pub async fn end_search(app: App<'_>, id: String, switch_off: bool) -> Result<Pack> {
    app.store.lock().await.end_search(&id, switch_off)
}
