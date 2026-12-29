//! One chapter: find its pages, save the images, pack them.

use super::{
    Emit, Event, Job,
    image::{extension, save_image},
};
use crate::{files, sites, store::Settings};
use futures::{StreamExt, stream};
use std::path::Path;
use tokio::fs;
use url::Url;

/// Kept low on purpose: these are small sites.
const PARALLEL_IMAGES: usize = 4;

pub(super) struct Failure {
    pub message: String,
    pub partial: bool,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            partial: false,
        }
    }
}

pub(super) async fn download_chapter(
    client: &reqwest::Client,
    job: &Job,
    chapter: &str,
    emit: Emit<'_>,
) -> Result<(), Failure> {
    let pages = sites::fetch_pages(client, job.site, &job.book_url, chapter).await?;
    save_chapter(client, &job.title, chapter, &pages, &job.settings, emit).await
}

pub(super) async fn save_chapter(
    client: &reqwest::Client,
    title: &str,
    chapter: &str,
    pages: &[Url],
    settings: &Settings,
    emit: Emit<'_>,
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
        let reader = settings.reader;
        tauri::async_runtime::spawn_blocking(move || files::create_cbz(&source, &target, reader))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| Failure {
                message: format!(
                    "Images enregistrées, mais échec de la création de {} : {e}",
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

pub(super) async fn delete_images(dir: &Path) -> Result<(), String> {
    fs::remove_dir_all(dir).await.map_err(|e| {
        format!(
            "CBZ créé, mais suppression de {} impossible : {e}",
            dir.display()
        )
    })
}
