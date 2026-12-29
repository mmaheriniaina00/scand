//! Finds out what is already downloaded.

use super::{
    bundle::open_bundle,
    paths::{book_dir, bundle_path, cbz_path, chapter_dir, chapter_name},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OnDisk {
    Partial,
    Done,
}

pub(super) fn is_finished_file(path: &Path) -> bool {
    path.extension().is_none_or(|e| e != "part")
        && path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

pub(super) fn images_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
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
    let bundled = open_bundle(&bundle_path(output, title))
        .ok()
        .flatten()
        .map(|(_, chapters)| chapters)
        .unwrap_or_default();
    chapters
        .iter()
        .filter_map(|chapter| {
            if bundled.contains_key(&chapter_name(title, chapter))
                || is_finished_file(&cbz_path(output, title, chapter))
            {
                return Some((chapter.clone(), OnDisk::Done));
            }
            let state = scan_images(
                &chapter_dir(output, title, chapter),
                page_counts.get(chapter),
            )?;
            Some((chapter.clone(), state))
        })
        .collect()
}

pub(super) fn scan_images(dir: &Path, expected: Option<&usize>) -> Option<OnDisk> {
    let found = images_in(dir).ok()?.len();
    match expected {
        _ if found == 0 => None,
        Some(expected) if found >= *expected => Some(OnDisk::Done),
        _ => Some(OnDisk::Partial),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
