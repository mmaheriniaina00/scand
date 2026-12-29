//! Downloads chapters one after the other, a few images at a time.

use crate::{
    files,
    sites::{self, Site},
    store::Settings,
};
use futures::{StreamExt, stream};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::fs;
use tokio_util::sync::CancellationToken;
use url::Url;

/// Kept low on purpose: these are small sites.
const PARALLEL_IMAGES: usize = 4;
const ATTEMPTS: u32 = 3;

pub struct Job {
    pub site: Site,
    pub book_url: String,
    pub title: String,
    /// Chapters to download.
    pub chapters: Vec<String>,
    /// Every chapter of the book, and the page counts known so far.
    pub all_chapters: Vec<String>,
    pub page_counts: HashMap<String, usize>,
    pub settings: Settings,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    ChapterStarted {
        chapter: String,
    },
    Pages {
        chapter: String,
        done: usize,
        total: usize,
    },
    ChapterDone {
        chapter: String,
    },
    /// `partial`: some images were saved, running the chapter again resumes it.
    ChapterFailed {
        chapter: String,
        message: String,
        partial: bool,
    },
    /// Chapters are downloaded, the CBZ of the whole book is being written.
    Bundling,
    /// `error`: the CBZ of the whole book could not be written.
    Finished {
        cancelled: bool,
        error: Option<String>,
    },
}

pub async fn run(
    client: &reqwest::Client,
    job: &Job,
    cancel: &CancellationToken,
    emit: &(dyn Fn(Event) + Send + Sync),
) {
    let mut saved = Vec::new();
    for chapter in &job.chapters {
        if cancel.is_cancelled() {
            break;
        }
        emit(Event::ChapterStarted {
            chapter: chapter.clone(),
        });
        // Dropping the future aborts in-flight requests; finished images stay for the next run.
        let outcome = tokio::select! {
            biased;
            () = cancel.cancelled() => break,
            outcome = download_chapter(client, job, chapter, emit) => outcome,
        };
        emit(match outcome {
            Ok(()) => {
                saved.push(chapter.clone());
                Event::ChapterDone {
                    chapter: chapter.clone(),
                }
            }
            Err(Failure { message, partial }) => Event::ChapterFailed {
                chapter: chapter.clone(),
                message,
                partial,
            },
        });
    }
    let cancelled = cancel.is_cancelled();
    // Once per run, even a stopped one: each update rewrites the whole file.
    let error = if job.settings.create_cbz && job.settings.single_cbz && !saved.is_empty() {
        emit(Event::Bundling);
        bundle(job, saved).await.err()
    } else {
        None
    };
    emit(Event::Finished { cancelled, error });
}

async fn bundle(job: &Job, saved: Vec<String>) -> Result<(), String> {
    let (output, title) = (job.settings.output_dir.clone(), job.title.clone());
    let screen = job.settings.reader_screen();
    let (chapters, page_counts) = (job.all_chapters.clone(), job.page_counts.clone());
    let image_dirs = tauri::async_runtime::spawn_blocking(move || {
        files::update_bundle(&output, &title, &saved, &chapters, &page_counts, screen)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| {
        format!(
            "Images enregistrées, mais création de {} impossible : {e}",
            files::bundle_path(&job.settings.output_dir, &job.title).display()
        )
    })?;
    if job.settings.delete_images_after_cbz {
        for dir in image_dirs {
            delete_images(&dir).await?;
        }
    }
    Ok(())
}

async fn delete_images(dir: &Path) -> Result<(), String> {
    fs::remove_dir_all(dir).await.map_err(|e| {
        format!(
            "CBZ créé, mais suppression de {} impossible : {e}",
            dir.display()
        )
    })
}

struct Failure {
    message: String,
    partial: bool,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            partial: false,
        }
    }
}

async fn download_chapter(
    client: &reqwest::Client,
    job: &Job,
    chapter: &str,
    emit: &(dyn Fn(Event) + Send + Sync),
) -> Result<(), Failure> {
    let pages = sites::fetch_pages(client, job.site, &job.book_url, chapter).await?;
    save_chapter(client, &job.title, chapter, &pages, &job.settings, emit).await
}

async fn save_chapter(
    client: &reqwest::Client,
    title: &str,
    chapter: &str,
    pages: &[Url],
    settings: &Settings,
    emit: &(dyn Fn(Event) + Send + Sync),
) -> Result<(), Failure> {
    let output = &settings.output_dir;
    let dir = files::chapter_dir(output, title, chapter);
    fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("Impossible de créer {} : {e}", dir.display()))?;

    let total = pages.len();
    emit(Event::Pages {
        chapter: chapter.into(),
        done: 0,
        total,
    });

    let mut downloads = stream::iter(pages.iter().cloned().enumerate())
        .map(|(index, url)| {
            // Numbered by position, so a missing page never shifts the following ones.
            let path = dir.join(files::image_name(index + 1, extension(&url)));
            async move { (index + 1, save_image(client, &url, &path).await) }
        })
        .buffer_unordered(PARALLEL_IMAGES);

    let mut done = 0;
    let mut errors = Vec::new();
    while let Some((page, result)) = downloads.next().await {
        match result {
            Ok(()) => {
                done += 1;
                emit(Event::Pages {
                    chapter: chapter.into(),
                    done,
                    total,
                });
            }
            Err(message) => errors.push((page, message)),
        }
    }
    drop(downloads);

    errors.sort();
    if let Some((page, message)) = errors.first() {
        return Err(Failure {
            message: format!(
                "{} page(s) sur {total} en échec. Page {page} : {message}",
                errors.len()
            ),
            partial: done > 0,
        });
    }

    if settings.create_cbz && !settings.single_cbz {
        let cbz = files::cbz_path(output, title, chapter);
        let (source, target) = (dir.clone(), cbz.clone());
        let screen = settings.reader_screen();
        tauri::async_runtime::spawn_blocking(move || files::create_cbz(&source, &target, screen))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| Failure {
                message: format!(
                    "Images enregistrées, mais création de {} impossible : {e}",
                    cbz.display()
                ),
                partial: true,
            })?;
        if settings.delete_images_after_cbz {
            delete_images(&dir).await?;
        }
    }
    Ok(())
}

fn extension(url: &Url) -> &str {
    Path::new(url.path())
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.len() <= 4 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("jpg")
}

async fn save_image(client: &reqwest::Client, url: &Url, path: &PathBuf) -> Result<(), String> {
    if fs::metadata(path).await.is_ok_and(|m| m.len() > 0) {
        return Ok(());
    }
    let mut attempt = 1;
    let bytes = loop {
        match fetch_image(client, url).await {
            Ok(bytes) => break bytes,
            Err((message, retry)) if !retry || attempt == ATTEMPTS => return Err(message),
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(500 * u64::from(attempt))).await;
                attempt += 1;
            }
        }
    };
    let partial = path.with_added_extension("part");
    let written = async {
        fs::write(&partial, &bytes).await?;
        fs::rename(&partial, path).await
    };
    written
        .await
        .map_err(|e| format!("écriture impossible ({e})"))
}

/// The error says whether trying again may help.
async fn fetch_image(client: &reqwest::Client, url: &Url) -> Result<Vec<u8>, (String, bool)> {
    let network = |e: reqwest::Error| (sites::describe(&e).to_string(), true);
    let response = client.get(url.clone()).send().await.map_err(network)?;
    let status = response.status();
    if !status.is_success() {
        let retry = status.is_server_error() || status.as_u16() == 429;
        return Err((format!("HTTP {}", status.as_u16()), retry));
    }
    let is_html = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/"));
    let bytes = response.bytes().await.map_err(network)?;
    if is_html || bytes.is_empty() {
        return Err(("le site n'a pas renvoyé d'image".into(), false));
    }
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::Mutex,
    };

    /// Tiny local server: `/ok*` is an image, `/html*` a web page, anything else a 404.
    fn serve() -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut buffer = [0; 2048];
                let n = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..n]).to_string();
                let (status, kind) = match request.split(' ').nth(1).unwrap_or("") {
                    p if p.starts_with("/ok") => ("200 OK", "image/jpeg"),
                    p if p.starts_with("/html") => ("200 OK", "text/html"),
                    _ => ("404 Not Found", "text/html"),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndata"
                );
            }
        });
        Url::parse(&base).unwrap()
    }

    async fn save(
        paths: &[&str],
        output: &Path,
        delete: bool,
    ) -> (Result<(), Failure>, Vec<Event>) {
        let base = serve();
        let pages: Vec<Url> = paths.iter().map(|p| base.join(p).unwrap()).collect();
        let settings = Settings {
            output_dir: output.into(),
            delete_images_after_cbz: delete,
            ..Settings::default()
        };
        let events = Mutex::new(Vec::new());
        let emit = |e| events.lock().unwrap().push(e);
        let result = save_chapter(&sites::http_client(), "A", "1", &pages, &settings, &emit).await;
        (result, events.into_inner().unwrap())
    }

    #[tokio::test]
    async fn complete_chapter_becomes_a_cbz() {
        let tmp = tempfile::tempdir().unwrap();
        let (result, events) = save(&["ok1.jpg", "ok2.webp"], tmp.path(), true).await;
        assert!(result.is_ok());
        assert_eq!(
            events.last(),
            Some(&Event::Pages {
                chapter: "1".into(),
                done: 2,
                total: 2
            })
        );
        assert!(files::cbz_path(tmp.path(), "A", "1").exists());
        assert!(!files::chapter_dir(tmp.path(), "A", "1").exists());
    }

    #[tokio::test]
    async fn missing_page_keeps_images_numbering_and_makes_no_cbz() {
        let tmp = tempfile::tempdir().unwrap();
        let (result, _) = save(
            &["ok1.jpg", "gone.jpg", "html3.jpg", "ok4.jpg"],
            tmp.path(),
            true,
        )
        .await;
        let failure = result.err().unwrap();
        assert!(failure.partial);
        assert!(
            failure.message.contains("2 page(s) sur 4"),
            "{}",
            failure.message
        );
        let dir = files::chapter_dir(tmp.path(), "A", "1");
        assert!(dir.join("001.jpg").exists());
        assert!(!dir.join("003.jpg").exists());
        assert!(dir.join("004.jpg").exists());
        assert!(!files::cbz_path(tmp.path(), "A", "1").exists());
    }

    #[tokio::test]
    async fn bundling_replaces_chapter_cbz_and_removes_images() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = Settings {
            output_dir: tmp.path().into(),
            single_cbz: true,
            ..Settings::default()
        };
        let pages = [serve().join("ok1.jpg").unwrap()];
        let client = sites::http_client();
        let saved = save_chapter(&client, "A", "1", &pages, &settings, &|_| {}).await;
        assert!(saved.is_ok());
        assert!(!files::cbz_path(tmp.path(), "A", "1").exists());

        let job = Job {
            site: Site::ScanVf,
            book_url: "https://invalid.invalid".into(),
            title: "A".into(),
            chapters: vec!["1".into()],
            all_chapters: vec!["1".into()],
            page_counts: HashMap::new(),
            settings,
        };
        bundle(&job, vec!["1".into()]).await.unwrap();
        assert!(files::bundle_path(tmp.path(), "A").exists());
        assert!(!files::chapter_dir(tmp.path(), "A", "1").exists());
    }

    #[tokio::test]
    async fn cancelled_job_stops_without_starting() {
        let cancel = CancellationToken::new();
        cancel.cancel();
        let job = Job {
            site: Site::ScanVf,
            book_url: "https://invalid.invalid".into(),
            title: "A".into(),
            chapters: vec!["1".into()],
            all_chapters: vec!["1".into()],
            page_counts: HashMap::new(),
            settings: Settings::default(),
        };
        let events = Mutex::new(Vec::new());
        run(&sites::http_client(), &job, &cancel, &|e| {
            events.lock().unwrap().push(e)
        })
        .await;
        assert_eq!(
            events.into_inner().unwrap(),
            [Event::Finished {
                cancelled: true,
                error: None
            }]
        );
    }

    /// Talks to the real sites: `cargo test -- --ignored`
    #[tokio::test]
    #[ignore = "network"]
    async fn live_chapter_to_cbz() {
        let tmp = tempfile::tempdir().unwrap();
        let job = Job {
            site: Site::LelScan,
            book_url: "https://lelscan.net/one-piece/".into(),
            title: "One Piece".into(),
            chapters: vec!["1142".into(), "99999".into()],
            all_chapters: vec!["1142".into()],
            page_counts: HashMap::new(),
            settings: Settings {
                output_dir: tmp.path().into(),
                ..Settings::default()
            },
        };
        let events = Mutex::new(Vec::new());
        let cancel = CancellationToken::new();
        run(&sites::http_client(), &job, &cancel, &|e| {
            events.lock().unwrap().push(e)
        })
        .await;
        let events = events.into_inner().unwrap();
        assert!(
            events.contains(&Event::ChapterDone {
                chapter: "1142".into()
            }),
            "{events:?}"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::ChapterFailed { partial: false, .. }))
        );
        let cbz = files::cbz_path(tmp.path(), "One Piece", "1142");
        let zip = zip::ZipArchive::new(std::fs::File::open(cbz).unwrap()).unwrap();
        assert_eq!(zip.len(), 16);
    }
}
