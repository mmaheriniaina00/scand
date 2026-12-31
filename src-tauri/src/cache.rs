//! What the sites say about a manga, kept in the cache folder: covers and summaries.

use crate::sites::{Manga, Result};
use std::{
    io,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};
use tokio::fs;

pub fn path(handle: &AppHandle, folder: &str, manga: &Manga) -> Result<PathBuf> {
    let cache = handle.path().app_cache_dir().map_err(|e| e.to_string())?;
    // A slug is one segment of a URL, so it holds no slash
    let name = format!("{} {}", manga.site.name(), manga.slug);
    Ok(cache.join(folder).join(name))
}

/// Without this file, the site is only asked again: a failure is not worth more than a log.
pub async fn save(path: &Path, bytes: &[u8]) {
    if let Err(error) = write(path, bytes).await {
        eprintln!("{}: {error}", path.display());
    }
}

async fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).await?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    fs::write(&partial, bytes).await?;
    fs::rename(partial, path).await
}
