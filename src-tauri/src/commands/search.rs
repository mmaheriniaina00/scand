use crate::{
    cache,
    sites::{self, Hit, Manga, Site, Version},
    state::App,
};
use tauri::{AppHandle, State};
use tokio::{fs, sync::Semaphore};

/// Each summary takes a whole page of a small site, and a search shows many.
static SUMMARIES: Semaphore = Semaphore::const_new(4);

/// Looks for a title on one site.
#[tauri::command]
pub async fn search(app: State<'_, App>, site: Site, query: String) -> Result<Vec<Hit>, String> {
    sites::search(&app.client, site, query.trim()).await
}

/// The books behind a search result or a pasted URL: pass one of them to `add_book`.
#[tauri::command]
pub async fn list_versions(app: State<'_, App>, url: String) -> Result<Vec<Version>, String> {
    sites::fetch_versions(&app.client, url.trim()).await
}

/// What the manga of a search result or a book is about, if its site says it.
#[tauri::command]
pub async fn load_summary(
    handle: AppHandle,
    app: State<'_, App>,
    url: String,
) -> Result<Option<String>, String> {
    let manga = Manga::of(&url)?;
    let path = cache::path(&handle, "summaries", &manga)?;
    if let Ok(summary) = fs::read_to_string(&path).await {
        return Ok(Some(summary));
    }
    let _slot = SUMMARIES.acquire().await.map_err(|e| e.to_string())?;
    let summary = manga.fetch_summary(&app.client).await?;
    if let Some(summary) = &summary {
        cache::save(&path, summary.as_bytes()).await;
    }
    Ok(summary)
}
