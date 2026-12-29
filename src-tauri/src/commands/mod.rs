//! Everything the UI can call. `src/api/` mirrors these commands and types by hand.

pub mod download;
pub mod library;
pub mod reading;
pub mod search;
pub mod settings;

use std::path::Path;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

fn open_folder(handle: &AppHandle, dir: &Path) -> Result<(), String> {
    handle
        .opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Impossible d'ouvrir {} : {e}", dir.display()))
}
