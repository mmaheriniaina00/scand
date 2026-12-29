use super::open_folder;
use crate::{
    download::{self, Event, Job},
    files,
    state::App,
    store::Store,
};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio_util::sync::CancellationToken;

#[tauri::command]
pub fn start_download(
    handle: AppHandle,
    app: State<'_, App>,
    url: String,
    chapters: Vec<String>,
) -> Result<(), String> {
    let job = plan(&app.store(), &url, chapters)?;
    let cancel = app.begin_download()?;
    tauri::async_runtime::spawn(run(handle, job, cancel));
    Ok(())
}

#[tauri::command]
pub fn cancel_download(app: State<'_, App>) {
    app.cancel_download();
}

fn plan(store: &Store, url: &str, chapters: Vec<String>) -> Result<Job, String> {
    let book = store
        .book(url)
        .ok_or("Ce manga n'est plus dans la bibliothèque.")?;
    Ok(Job {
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
    })
}

/// Runs the job, passing its events on to the UI and keeping the app state in step.
async fn run(handle: AppHandle, job: Job, cancel: CancellationToken) {
    let app = handle.state::<App>();
    let saved_any = AtomicBool::new(false);
    let emit = |event: Event| {
        match &event {
            Event::Pages {
                chapter,
                done: 0,
                total,
            } => {
                let saved = app
                    .store()
                    .remember_page_count(&job.book_url, chapter, *total);
                if let Err(error) = saved {
                    eprintln!("{error}");
                }
            }
            Event::ChapterDone { .. } => saved_any.store(true, Ordering::Relaxed),
            Event::Finished { .. } => app.end_download(),
            _ => {}
        }
        let _ = handle.emit("download", event);
    };
    download::run(&app.client, &job, &cancel, &emit).await;

    if job.settings.open_folder_when_done
        && !cancel.is_cancelled()
        && saved_any.load(Ordering::Relaxed)
    {
        let dir = files::book_dir(&job.settings.output_dir, &job.title);
        if let Err(error) = open_folder(&handle, &dir) {
            eprintln!("{error}");
        }
    }
}
