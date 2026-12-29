mod download;
mod files;
mod reader;
mod sites;
mod store;

use download::{Event, Job};
use files::OnDisk;
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};
use store::{Book, Settings, Store};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio_util::sync::CancellationToken;

struct App {
    client: reqwest::Client,
    store: Mutex<Store>,
    /// Set while a download is running.
    running: Mutex<Option<CancellationToken>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A book as the UI needs it: library entry plus what is on disk.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BookView {
    url: String,
    site: sites::Site,
    title: String,
    chapters: Vec<String>,
    on_disk: HashMap<String, OnDisk>,
}

impl BookView {
    fn new(book: &Book, settings: &Settings) -> Self {
        Self {
            url: book.url.clone(),
            site: book.site,
            title: book.title.clone(),
            chapters: book.chapters.clone(),
            on_disk: files::scan_book(
                &settings.output_dir,
                &book.title,
                &book.chapters,
                &book.page_counts,
            ),
        }
    }
}

#[derive(Serialize)]
struct Library {
    settings: Settings,
    books: Vec<BookView>,
}

#[derive(Serialize)]
struct Added {
    book: BookView,
    /// Chapter named in the pasted URL, if the site has it.
    chapter: Option<String>,
}

#[tauri::command(async)]
fn load_library(app: State<'_, App>) -> Library {
    let data = lock(&app.store).data.clone();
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
async fn add_book(app: State<'_, App>, url: String) -> Result<Added, String> {
    let target = sites::parse_url(&url)?;
    let info = sites::fetch_book(&app.client, &target).await?;

    let mut store = lock(&app.store);
    let index = match store
        .data
        .books
        .iter()
        .position(|b| b.url == target.book_url)
    {
        // The title is kept: it names the folders already on disk.
        Some(index) => {
            store.data.books[index].chapters = info.chapters;
            index
        }
        None => {
            let title = unique_title(&store.data.books, info.title, target.site);
            store.data.books.push(Book {
                url: target.book_url,
                site: target.site,
                title,
                chapters: info.chapters,
                page_counts: HashMap::new(),
            });
            store.data.books.len() - 1
        }
    };
    store.save()?;
    let book = &store.data.books[index];
    Ok(Added {
        chapter: target.chapter.filter(|c| book.chapters.contains(c)),
        book: BookView::new(book, &store.data.settings),
    })
}

/// The title names the download folder: the same manga from two sites must not share one.
fn unique_title(books: &[Book], title: String, site: sites::Site) -> String {
    let folder = files::safe_name(&title);
    if books.iter().any(|b| files::safe_name(&b.title) == folder) {
        format!("{title} ({})", site.name())
    } else {
        title
    }
}

/// Forgets the book; downloaded files are left alone.
#[tauri::command]
fn remove_book(app: State<'_, App>, url: String) -> Result<(), String> {
    let mut store = lock(&app.store);
    store.data.books.retain(|b| b.url != url);
    store.save()
}

#[tauri::command]
fn save_settings(app: State<'_, App>, settings: Settings) -> Result<(), String> {
    if !settings.output_dir.is_absolute() {
        return Err("Choisis un dossier de téléchargement.".into());
    }
    let sides = [settings.reader_width, settings.reader_height];
    if !sides.iter().all(|side| (300..=5000).contains(side)) {
        return Err("Choisis une taille d'écran entre 300 et 5000 pixels.".into());
    }
    let mut store = lock(&app.store);
    store.data.settings = settings;
    store.save()
}

#[tauri::command]
fn start_download(
    handle: AppHandle,
    app: State<'_, App>,
    url: String,
    chapters: Vec<String>,
) -> Result<(), String> {
    let job = {
        let store = lock(&app.store);
        let book = store
            .data
            .books
            .iter()
            .find(|b| b.url == url)
            .ok_or("Ce manga n'est plus dans la bibliothèque.")?;
        Job {
            site: book.site,
            book_url: book.url.clone(),
            title: book.title.clone(),
            all_chapters: book.chapters.clone(),
            page_counts: book.page_counts.clone(),
            // Only known chapters: ids become file names.
            chapters: chapters
                .into_iter()
                .filter(|c| book.chapters.contains(c))
                .collect(),
            settings: store.data.settings.clone(),
        }
    };

    let cancel = CancellationToken::new();
    {
        let mut running = lock(&app.running);
        if running.is_some() {
            return Err("Un téléchargement est déjà en cours.".into());
        }
        *running = Some(cancel.clone());
    }

    tauri::async_runtime::spawn(async move {
        let app = handle.state::<App>();
        let saved_any = Mutex::new(false);
        let emit = |event: Event| {
            match &event {
                Event::Pages {
                    chapter,
                    done: 0,
                    total,
                } => remember_page_count(&app, &job.book_url, chapter, *total),
                Event::ChapterDone { .. } => *lock(&saved_any) = true,
                Event::Finished { .. } => *lock(&app.running) = None,
                _ => {}
            }
            let _ = handle.emit("download", event);
        };
        download::run(&app.client, &job, &cancel, &emit).await;

        if job.settings.open_folder_when_done && !cancel.is_cancelled() && *lock(&saved_any) {
            let dir = files::book_dir(&job.settings.output_dir, &job.title);
            if let Err(error) = open(&handle, &dir) {
                eprintln!("{error}");
            }
        }
    });
    Ok(())
}

fn remember_page_count(app: &App, book_url: &str, chapter: &str, total: usize) {
    let mut store = lock(&app.store);
    if let Some(book) = store.data.books.iter_mut().find(|b| b.url == book_url) {
        book.page_counts.insert(chapter.into(), total);
        if let Err(error) = store.save() {
            eprintln!("{error}");
        }
    }
}

#[tauri::command]
fn cancel_download(app: State<'_, App>) {
    if let Some(cancel) = lock(&app.running).as_ref() {
        cancel.cancel();
    }
}

#[tauri::command]
fn open_book_folder(handle: AppHandle, app: State<'_, App>, url: String) -> Result<(), String> {
    let dir = {
        let store = lock(&app.store);
        let output = &store.data.settings.output_dir;
        store
            .data
            .books
            .iter()
            .find(|b| b.url == url)
            .map(|b| files::book_dir(output, &b.title))
            .filter(|dir| dir.is_dir())
            .ok_or("Rien n'a encore été téléchargé pour ce manga.")?
    };
    open(&handle, &dir)
}

fn open(handle: &AppHandle, dir: &std::path::Path) -> Result<(), String> {
    handle
        .opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Impossible d'ouvrir {} : {e}", dir.display()))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paths = app.path();
            let downloads = paths.download_dir().or_else(|_| paths.home_dir())?;
            let store = Store::load(
                paths.app_config_dir()?.join("library.json"),
                downloads.join("scand"),
            )?;
            app.manage(App {
                client: sites::http_client(),
                store: Mutex::new(store),
                running: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_library,
            add_book,
            remove_book,
            save_settings,
            start_download,
            cancel_download,
            open_book_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running scand");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_manga_from_two_sites_gets_two_folders() {
        let book = Book {
            url: "https://lelscan.net/one-piece/".into(),
            site: sites::Site::LelScan,
            title: "One Piece".into(),
            chapters: vec![],
            page_counts: HashMap::new(),
        };
        let add = |books: &[Book]| unique_title(books, "One Piece".into(), sites::Site::ScanVf);
        assert_eq!(add(&[]), "One Piece");
        assert_eq!(add(&[book]), "One Piece (scan-vf.net)");
    }
}
