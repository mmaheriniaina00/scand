use crate::{
    sites::{self, Hit, Site, Version},
    state::App,
};
use tauri::State;

/// One site at a time, so that a slow one does not hold back the others.
#[tauri::command]
pub async fn search(app: State<'_, App>, site: Site, query: String) -> Result<Vec<Hit>, String> {
    sites::search(&app.client, site, query.trim()).await
}

/// The books behind a search result or a pasted URL: pass one of them to `add_book`.
#[tauri::command]
pub async fn list_versions(app: State<'_, App>, url: String) -> Result<Vec<Version>, String> {
    sites::fetch_versions(&app.client, url.trim()).await
}
