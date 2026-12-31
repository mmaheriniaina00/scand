//! Settings and library, saved as one JSON file in the user's config folder.

use crate::{
    files,
    reader::Reader,
    sites::{BookInfo, Site, Target},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The one the search asks.
    pub site: Site,
    pub output_dir: PathBuf,
    pub create_cbz: bool,
    /// One CBZ for the whole book instead of one per chapter.
    pub single_cbz: bool,
    pub delete_images_after_cbz: bool,
    /// Pages are cut and scaled for this device.
    pub reader: Reader,
    pub open_folder_when_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            site: Site::default(),
            output_dir: PathBuf::new(),
            create_cbz: true,
            single_cbz: false,
            delete_images_after_cbz: true,
            reader: Reader::default(),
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
    /// Where the user stopped reading.
    #[serde(default)]
    pub reading: Option<Reading>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub chapter: String,
    /// Starts at 1.
    pub page: usize,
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
            Ok(bytes) => parse(&bytes).or_else(|error| {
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

    pub fn book(&self, url: &str) -> Option<&Book> {
        self.data.books.iter().find(|b| b.url == url)
    }

    /// Adds a book, or refreshes its chapter list when it is already in the library.
    pub fn add_book(&mut self, target: Target, info: BookInfo) -> Result<&Book, String> {
        let books = &mut self.data.books;
        let index = match books.iter().position(|b| b.url == target.book_url) {
            // The title is kept: it names the folders already on disk.
            Some(index) => {
                books[index].chapters = info.chapters;
                index
            }
            None => {
                let title = unique_title(books, info.title, target.site);
                books.push(Book {
                    url: target.book_url,
                    site: target.site,
                    title,
                    chapters: info.chapters,
                    page_counts: HashMap::new(),
                    reading: None,
                });
                books.len() - 1
            }
        };
        self.save()?;
        Ok(&self.data.books[index])
    }

    pub fn remove_book(&mut self, url: &str) -> Result<(), String> {
        self.data.books.retain(|b| b.url != url);
        self.save()
    }

    pub fn remember_page_count(
        &mut self,
        url: &str,
        chapter: &str,
        total: usize,
    ) -> Result<(), String> {
        let Some(book) = self.data.books.iter_mut().find(|b| b.url == url) else {
            return Ok(());
        };
        book.page_counts.insert(chapter.into(), total);
        self.save()
    }

    pub fn save_reading(&mut self, url: &str, reading: Reading) -> Result<(), String> {
        let Some(book) = self.data.books.iter_mut().find(|b| b.url == url) else {
            return Ok(());
        };
        book.reading = Some(reading);
        self.save()
    }
}

/// Sites scand no longer has.
const GONE_SITES: [&str; 1] = ["lel-scan"];

/// Books of a site that is gone are left out, else they would make the whole library unreadable.
/// Their files stay on disk.
fn parse(bytes: &[u8]) -> serde_json::Result<Data> {
    let mut json: Value = serde_json::from_slice(bytes)?;
    if let Some(books) = json.get_mut("books").and_then(Value::as_array_mut) {
        books.retain(|book| {
            let site = book["site"].as_str();
            !site.is_some_and(|site| GONE_SITES.contains(&site))
        });
    }
    serde_json::from_value(json)
}

/// The title names the download folder: the same manga from two sites must not share one.
fn unique_title(books: &[Book], title: String, site: Site) -> String {
    let folder = files::safe_name(&title);
    if books.iter().any(|b| files::safe_name(&b.title) == folder) {
        format!("{title} ({})", site.name())
    } else {
        title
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

    #[test]
    fn settings_saved_before_the_choice_of_a_site_are_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("data.json");
        fs::write(&path, r#"{"settings":{"outputDir":"/mangas"}}"#).unwrap();
        let settings = Store::load(path, "/x".into()).unwrap().data.settings;
        assert_eq!(settings.output_dir, PathBuf::from("/mangas"));
        assert_eq!(settings.site, Site::AnimeSama);
    }

    #[test]
    fn books_of_a_site_that_is_gone_do_not_take_the_others_away() {
        let book =
            |site| format!(r#"{{"url":"{site}","site":"{site}","title":"A","chapters":[]}}"#);
        let json = |site| format!(r#"{{"books":[{},{}]}}"#, book("scan-vf"), book(site));
        let books = parse(json("lel-scan").as_bytes()).unwrap().books;
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].site, Site::ScanVf);
        // Anything else is a broken file, to be set aside
        assert!(parse(json("other").as_bytes()).is_err());
    }

    #[test]
    fn same_manga_from_two_sites_gets_two_folders() {
        let book = Book {
            url: "https://sushiscan.net/catalogue/one-piece/".into(),
            site: Site::SushiScan,
            title: "One Piece".into(),
            chapters: vec![],
            page_counts: HashMap::new(),
            reading: None,
        };
        let add = |books: &[Book]| unique_title(books, "One Piece".into(), Site::ScanVf);
        assert_eq!(add(&[]), "One Piece");
        assert_eq!(add(&[book]), "One Piece (scan-vf.net)");
    }
}
