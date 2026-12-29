//! Settings and library, saved as one JSON file in the user's config folder.

use crate::{reader::Screen, sites::Site};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub output_dir: PathBuf,
    pub create_cbz: bool,
    /// One CBZ for the whole book instead of one per chapter.
    pub single_cbz: bool,
    pub delete_images_after_cbz: bool,
    /// Cut and scale pages for an e-reader when creating a CBZ.
    pub fit_to_reader: bool,
    pub reader_width: u32,
    pub reader_height: u32,
    pub open_folder_when_done: bool,
}

impl Settings {
    pub fn reader_screen(&self) -> Option<Screen> {
        self.fit_to_reader.then_some(Screen {
            width: self.reader_width,
            height: self.reader_height,
        })
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::new(),
            create_cbz: true,
            single_cbz: false,
            delete_images_after_cbz: true,
            fit_to_reader: false,
            reader_width: 1072,
            reader_height: 1448,
            open_folder_when_done: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    /// Canonical URL of the book page, unique in the library.
    pub url: String,
    pub site: Site,
    pub title: String,
    pub chapters: Vec<String>,
    /// Page count of chapters already looked up, to spot incomplete downloads.
    #[serde(default)]
    pub page_counts: HashMap<String, usize>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub settings: Settings,
    pub books: Vec<Book>,
}

pub struct Store {
    path: PathBuf,
    pub data: Data,
}

impl Store {
    /// An unreadable file is set aside rather than overwritten, so nothing is lost.
    pub fn load(path: PathBuf, default_output: PathBuf) -> io::Result<Self> {
        let mut data = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).or_else(|error| {
                let backup = path.with_extension("json.broken");
                eprintln!("{}: {error}, moved to {}", path.display(), backup.display());
                fs::rename(&path, backup).map(|()| Data::default())
            })?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(e),
        };
        if data.settings.output_dir.as_os_str().is_empty() {
            data.settings.output_dir = default_output;
        }
        Ok(Self { path, data })
    }

    pub fn save(&self) -> Result<(), String> {
        write_atomically(&self.path, &self.data)
            .map_err(|e| format!("Impossible d'enregistrer {} : {e}", self.path.display()))
    }
}

fn write_atomically(path: &Path, data: &Data) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension("json.part");
    fs::write(&partial, serde_json::to_vec_pretty(data)?)?;
    fs::rename(partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_broken_file_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sub/data.json");
        let mut store = Store::load(path.clone(), "/out".into()).unwrap();
        assert_eq!(store.data.settings.output_dir, PathBuf::from("/out"));
        store.data.settings.create_cbz = false;
        store.save().unwrap();
        assert!(
            !Store::load(path.clone(), "/x".into())
                .unwrap()
                .data
                .settings
                .create_cbz
        );

        fs::write(&path, "{oops").unwrap();
        assert!(
            Store::load(path.clone(), "/x".into())
                .unwrap()
                .data
                .books
                .is_empty()
        );
        assert_eq!(
            fs::read_to_string(path.with_extension("json.broken")).unwrap(),
            "{oops"
        );
    }
}
