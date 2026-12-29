//! Downloads chapters one after the other, a few images at a time.

mod chapter;
mod image;
#[cfg(test)]
mod tests;

use crate::{files, sites::Site, store::Settings};
use chapter::{Failure, delete_images, download_chapter};
use serde::Serialize;
use std::collections::HashMap;
use tokio_util::sync::CancellationToken;

/// Receives the progress of a job.
pub type Emit<'a> = &'a (dyn Fn(Event) + Send + Sync);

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

pub async fn run(client: &reqwest::Client, job: &Job, cancel: &CancellationToken, emit: Emit<'_>) {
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
    let reader = job.settings.reader;
    let (chapters, page_counts) = (job.all_chapters.clone(), job.page_counts.clone());
    let image_dirs = tauri::async_runtime::spawn_blocking(move || {
        files::update_bundle(&output, &title, &saved, &chapters, &page_counts, reader)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| {
        format!(
            "Images enregistrées, mais échec de la création de {} : {e}",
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
