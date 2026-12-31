use crate::{files, sites::Unit, state::App, store::Reading};
use tauri::{AppHandle, Manager, State};

/// Gets a downloaded chapter ready for the `page://` scheme, and returns its number of pages.
#[tauri::command]
pub async fn open_chapter(
    handle: AppHandle,
    app: State<'_, App>,
    url: String,
    chapter: String,
) -> Result<usize, String> {
    let unit = Unit::of(&url).name();
    let (output, title, page_count) = {
        let store = app.store();
        // Only known chapters: ids become file names.
        let book = store
            .book(&url)
            .filter(|book| book.chapters.contains(&chapter))
            .ok_or_else(|| format!("Ce {unit} n'est plus dans la bibliothèque."))?;
        (
            store.data.settings.output_dir.clone(),
            book.title.clone(),
            book.page_counts.get(&chapter).copied(),
        )
    };
    let cache = handle
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("reading");

    let id = chapter.clone();
    let pages = tauri::async_runtime::spawn_blocking(move || {
        files::open_chapter(&output, &title, &id, page_count.as_ref(), &cache)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("Impossible d'ouvrir le {unit} {chapter} : {e}"))?
    .filter(|pages| pages.len() > 0)
    .ok_or_else(|| format!("Le {unit} {chapter} n'est pas téléchargé en entier."))?;

    let count = pages.len();
    app.keep_open(url, chapter, pages);
    Ok(count)
}

/// Remembers the page the user is at, to resume there.
#[tauri::command]
pub fn save_reading(app: State<'_, App>, url: String, reading: Reading) -> Result<(), String> {
    app.store().save_reading(&url, reading)
}
