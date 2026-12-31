use super::open_folder;
use crate::{
    files::{self, OnDisk},
    sites::{self, Site, Unit},
    state::App,
    store::{Book, Reading, Settings},
};
use serde::Serialize;
use std::collections::HashMap;
use tauri::{AppHandle, State};

/// A book as the UI needs it: library entry plus what is on disk.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookView {
    url: String,
    site: Site,
    unit: Unit,
    title: String,
    chapters: Vec<String>,
    on_disk: HashMap<String, OnDisk>,
    reading: Option<Reading>,
}

impl BookView {
    fn new(book: &Book, settings: &Settings) -> Self {
        Self {
            url: book.url.clone(),
            site: book.site,
            unit: Unit::of(&book.url),
            title: book.title.clone(),
            chapters: book.chapters.clone(),
            on_disk: files::scan_book(
                &settings.output_dir,
                &book.title,
                &book.chapters,
                &book.page_counts,
            ),
            reading: book.reading.clone(),
        }
    }
}

#[derive(Serialize)]
pub struct Library {
    settings: Settings,
    books: Vec<BookView>,
}

#[derive(Serialize)]
pub struct Added {
    book: BookView,
    /// Chapter named in the pasted URL, if the site has it.
    chapter: Option<String>,
}

#[tauri::command(async)]
pub fn load_library(app: State<'_, App>) -> Library {
    let data = app.store().data.clone();
    Library {
        books: data
            .books
            .iter()
            .map(|b| BookView::new(b, &data.settings))
            .collect(),
        settings: data.settings,
    }
}

/// Adds a book, or refreshes its chapter list when it is already in the library.
#[tauri::command]
pub async fn add_book(app: State<'_, App>, url: String) -> Result<Added, String> {
    let mut target = sites::parse_url(&url)?;
    let info = sites::fetch_book(&app.client, &target).await?;
    let chapter = target.chapter.take();

    let mut store = app.store();
    let settings = store.data.settings.clone();
    let book = store.add_book(target, info)?;
    Ok(Added {
        chapter: chapter.filter(|c| book.chapters.contains(c)),
        book: BookView::new(book, &settings),
    })
}

/// Forgets the book; downloaded files are left alone.
#[tauri::command]
pub fn remove_book(app: State<'_, App>, url: String) -> Result<(), String> {
    app.store().remove_book(&url)
}

#[tauri::command]
pub fn open_book_folder(handle: AppHandle, app: State<'_, App>, url: String) -> Result<(), String> {
    let dir = {
        let store = app.store();
        store
            .book(&url)
            .map(|b| files::book_dir(&store.data.settings.output_dir, &b.title))
            .filter(|dir| dir.is_dir())
            .ok_or("Rien n'a encore été téléchargé pour ce manga.")?
    };
    open_folder(&handle, &dir)
}
