//! On-disk layout of downloads. Chapter numbers are padded so that whole chapters
//! list in order everywhere, even without natural sorting:
//!
//! ```text
//! <output>/One Piece/One Piece c0012.cbz
//! <output>/One Piece/One Piece c0012/001.jpg
//! ```

use serde::Serialize;
use std::{
    collections::HashMap,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OnDisk {
    Partial,
    Done,
}

/// Titles come from web pages: keep them from escaping the output folder or breaking on
/// filesystems shared with Windows.
pub fn safe_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned: String = cleaned.trim_matches(['.', ' ']).chars().take(60).collect();
    let cleaned = cleaned.trim_end();
    if cleaned.is_empty() {
        "Sans titre".into()
    } else {
        cleaned.into()
    }
}

pub fn book_dir(output: &Path, title: &str) -> PathBuf {
    output.join(safe_name(title))
}

/// "One Piece c0012", or "One Piece c1000.5"
fn chapter_name(title: &str, chapter: &str) -> String {
    let digits = chapter.chars().take_while(char::is_ascii_digit).count();
    let zeros = "0".repeat(4_usize.saturating_sub(digits));
    format!("{} c{zeros}{chapter}", safe_name(title))
}

pub fn chapter_dir(output: &Path, title: &str, chapter: &str) -> PathBuf {
    book_dir(output, title).join(chapter_name(title, chapter))
}

pub fn cbz_path(output: &Path, title: &str, chapter: &str) -> PathBuf {
    book_dir(output, title).join(format!("{}.cbz", chapter_name(title, chapter)))
}

/// `page` is the position in the chapter, starting at 1.
pub fn image_name(page: usize, extension: &str) -> String {
    format!("{page:03}.{extension}")
}

fn is_finished_file(path: &Path) -> bool {
    path.extension().is_none_or(|e| e != "part")
        && path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

fn images_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut images = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if is_finished_file(&path) {
            images.push(path);
        }
    }
    images.sort();
    Ok(images)
}

/// State of each chapter found on disk; chapters never downloaded are absent from the map.
pub fn scan_book(
    output: &Path,
    title: &str,
    chapters: &[String],
    page_counts: &HashMap<String, usize>,
) -> HashMap<String, OnDisk> {
    if !book_dir(output, title).is_dir() {
        return HashMap::new();
    }
    chapters
        .iter()
        .filter_map(|chapter| {
            if is_finished_file(&cbz_path(output, title, chapter)) {
                return Some((chapter.clone(), OnDisk::Done));
            }
            let found = images_in(&chapter_dir(output, title, chapter)).ok()?.len();
            match page_counts.get(chapter) {
                _ if found == 0 => None,
                Some(expected) if found >= *expected => Some((chapter.clone(), OnDisk::Done)),
                _ => Some((chapter.clone(), OnDisk::Partial)),
            }
        })
        .collect()
}

/// Writes next to the target then renames, so an interrupted run never leaves a truncated CBZ.
pub fn create_cbz(images_dir: &Path, target: &Path) -> io::Result<()> {
    let partial = target.with_added_extension("part");
    let result = write_cbz(images_dir, &partial).and_then(|()| fs::rename(&partial, target));
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

fn write_cbz(images_dir: &Path, target: &Path) -> io::Result<()> {
    let mut zip = ZipWriter::new(File::create(target)?);
    // Images are already compressed
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for image in images_in(images_dir)? {
        let name = image.file_name().unwrap_or_default().to_string_lossy();
        zip.start_file(name, options).map_err(io::Error::other)?;
        io::copy(&mut File::open(&image)?, &mut zip)?;
    }
    zip.finish().map_err(io::Error::other)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside_the_output_folder() {
        assert_eq!(safe_name("../../etc/passwd"), "etc passwd");
        assert_eq!(safe_name("Re:Zero ?"), "Re Zero");
        assert_eq!(safe_name(".."), "Sans titre");
        assert_eq!(safe_name("L'Attaque des Titans"), "L'Attaque des Titans");
        assert!(safe_name(&"進".repeat(200)).len() < 200);
    }

    #[test]
    fn chapters_sort_by_name() {
        let path = |chapter| cbz_path(Path::new("/out"), "A", chapter);
        assert_eq!(path("12"), Path::new("/out/A/A c0012.cbz"));
        assert_eq!(path("1000.5"), Path::new("/out/A/A c1000.5.cbz"));
        assert!(path("9") < path("10") && path("9.5") < path("10"));
    }

    #[test]
    fn cbz_holds_images_in_order_and_ignores_leftovers() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = chapter_dir(tmp.path(), "A", "1");
        fs::create_dir_all(&dir).unwrap();
        for name in ["002.jpg", "001.webp", "003.jpg.part"] {
            fs::write(dir.join(name), b"x").unwrap();
        }
        let cbz = cbz_path(tmp.path(), "A", "1");
        create_cbz(&dir, &cbz).unwrap();
        let zip = zip::ZipArchive::new(File::open(&cbz).unwrap()).unwrap();
        let names: Vec<_> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
        assert_eq!(names, ["001.webp", "002.jpg"]);
        assert!(!cbz.with_added_extension("part").exists());
    }

    #[test]
    fn scan_tells_done_partial_and_absent_apart() {
        let tmp = tempfile::tempdir().unwrap();
        let chapters: Vec<String> = ["1", "2", "3", "4"].map(String::from).into();
        for chapter in ["1", "2"] {
            let dir = chapter_dir(tmp.path(), "A", chapter);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("p.jpg"), b"x").unwrap();
        }
        fs::write(cbz_path(tmp.path(), "A", "3"), b"zip").unwrap();
        let counts = HashMap::from([("1".to_string(), 1), ("2".to_string(), 2)]);
        let found = scan_book(tmp.path(), "A", &chapters, &counts);
        assert_eq!(
            found,
            HashMap::from([
                ("1".to_string(), OnDisk::Done),
                ("2".to_string(), OnDisk::Partial),
                ("3".to_string(), OnDisk::Done),
            ])
        );
    }
}
