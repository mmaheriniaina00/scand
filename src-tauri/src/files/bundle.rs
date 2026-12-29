//! The CBZ holding every chapter of a book.

use super::{
    cbz::{Archive, add_images, add_pdf, open_zip, write_zip},
    paths::{bundle_path, bundled_name, cbz_path, chapter_dir, chapter_name},
    scan::{OnDisk, is_finished_file, scan_images},
};
use crate::reader::Reader;
use std::{
    collections::{BTreeMap, HashMap},
    io,
    path::{Path, PathBuf},
};

/// Entry positions in the bundle, by chapter name.
pub(super) type Entries = BTreeMap<String, Vec<usize>>;

/// The bundle and its entries grouped by chapter name, or `None` when there is no bundle yet.
/// Entries scand did not write form a group of their own.
pub(super) fn open_bundle(path: &Path) -> io::Result<Option<(Archive, Entries)>> {
    if !path.exists() {
        return Ok(None);
    }
    let archive = open_zip(path)?;
    let mut chapters = Entries::new();
    for (index, name) in archive.file_names().enumerate() {
        let name = name.map_err(io::Error::other)?;
        let chapter = name
            .rsplit_once(" p")
            .map_or(&*name, |(chapter, _)| chapter);
        chapters.entry(chapter.into()).or_default().push(index);
    }
    Ok(Some((archive, chapters)))
}

enum Source {
    Bundle(Vec<usize>),
    Images(PathBuf),
    Cbz(PathBuf),
}

/// Rewrites the bundle with the `fresh` chapters, whose images were just downloaded, plus
/// every other complete chapter on disk that it lacks. Returns the image folders it took in.
pub fn update_bundle(
    output: &Path,
    title: &str,
    fresh: &[String],
    chapters: &[String],
    page_counts: &HashMap<String, usize>,
    reader: Reader,
) -> io::Result<Vec<PathBuf>> {
    let target = bundle_path(output, title);
    let (mut old, bundled) = open_bundle(&target)?.unzip();

    // Chapter names are padded, so the map keeps chapters in reading order.
    let mut sources: BTreeMap<String, Source> = bundled
        .unwrap_or_default()
        .into_iter()
        .map(|(name, entries)| (name, Source::Bundle(entries)))
        .collect();
    for chapter in chapters {
        let name = chapter_name(title, chapter);
        let dir = chapter_dir(output, title, chapter);
        let cbz = cbz_path(output, title, chapter);
        let source = if fresh.contains(chapter) {
            Source::Images(dir)
        } else if sources.contains_key(&name) {
            continue;
        } else if is_finished_file(&cbz) {
            Source::Cbz(cbz)
        } else if scan_images(&dir, page_counts.get(chapter)) == Some(OnDisk::Done) {
            Source::Images(dir)
        } else {
            continue;
        };
        sources.insert(name, source);
    }

    write_zip(&target, |zip| {
        for (chapter, source) in &sources {
            match source {
                Source::Bundle(entries) => {
                    let old = old.as_mut().expect("entries come from the old bundle");
                    for &index in entries {
                        let entry = old.by_index_raw(index).map_err(io::Error::other)?;
                        zip.raw_copy_file(entry).map_err(io::Error::other)?;
                    }
                }
                Source::Images(dir) => {
                    add_images(zip, dir, reader.screen(), |name| {
                        bundled_name(chapter, name)
                    })?;
                }
                Source::Cbz(path) => {
                    let mut cbz = open_zip(path)?;
                    for index in 0..cbz.len() {
                        let entry = cbz.by_index_raw(index).map_err(io::Error::other)?;
                        if entry.is_dir() {
                            continue;
                        }
                        let name = bundled_name(chapter, &entry.name().map_err(io::Error::other)?);
                        zip.raw_copy_file_rename(entry, name)
                            .map_err(io::Error::other)?;
                    }
                }
            }
        }
        Ok(())
    })?;
    add_pdf(&target, reader)?;

    Ok(sources
        .into_values()
        .filter_map(|source| match source {
            Source::Images(dir) => Some(dir),
            _ => None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{create_cbz, scan_book};
    use std::fs;

    const KOBO: Reader = Reader::KoboClara;

    fn entries(path: &Path) -> Vec<(String, String)> {
        let mut zip = open_zip(path).unwrap();
        (0..zip.len())
            .map(|i| {
                let mut entry = zip.by_index(i).unwrap();
                let name = entry.name().unwrap().into_owned();
                (name, io::read_to_string(&mut entry).unwrap())
            })
            .collect()
    }

    #[test]
    fn bundle_gathers_complete_chapters_in_order_and_grows() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path();
        let images = |chapter: &str, content: &str| {
            let dir = chapter_dir(out, "A", chapter);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("001.jpg"), content).unwrap();
            dir
        };
        let chapters: Vec<String> = ["2", "9", "9.5", "10", "11"].map(String::from).into();
        let counts = HashMap::from([("9".to_string(), 1), ("11".to_string(), 2)]);

        // 2 has its own CBZ, 9 only images, 10 is fresh, 11 lacks a page
        let dir = images("2", "two");
        create_cbz(&dir, &cbz_path(out, "A", "2"), KOBO).unwrap();
        fs::remove_dir_all(dir).unwrap();
        let (nine, ten) = (images("9", "nine"), images("10", "ten"));
        images("11", "eleven");
        let taken = update_bundle(out, "A", &["10".into()], &chapters, &counts, KOBO).unwrap();
        assert_eq!(taken, [nine.clone(), ten.clone()]);
        assert!(cbz_path(out, "A", "2").exists());

        // Next run: a new chapter goes in the middle, a repeated one is replaced
        fs::remove_dir_all(nine).unwrap();
        fs::remove_file(cbz_path(out, "A", "2")).unwrap();
        images("9.5", "nine and a half");
        images("10", "ten again");
        let fresh = ["9.5".to_string(), "10".to_string()];
        update_bundle(out, "A", &fresh, &chapters, &counts, KOBO).unwrap();

        let bundle = bundle_path(out, "A");
        let expected = [
            ("A c0002 p001.jpg", "two"),
            ("A c0009 p001.jpg", "nine"),
            ("A c0009.5 p001.jpg", "nine and a half"),
            ("A c0010 p001.jpg", "ten again"),
        ]
        .map(|(name, content)| (name.to_string(), content.to_string()));
        assert_eq!(entries(&bundle), expected);
        assert!(expected.is_sorted());
        assert!(!bundle.with_added_extension("part").exists());

        fs::remove_dir_all(ten).unwrap();
        let found = scan_book(out, "A", &chapters, &counts);
        assert_eq!(found["2"], OnDisk::Done);
        assert_eq!(found["10"], OnDisk::Done);
        assert_eq!(found["11"], OnDisk::Partial);
    }

    #[test]
    fn unreadable_bundle_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = chapter_dir(tmp.path(), "A", "1");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("001.jpg"), b"x").unwrap();
        let bundle = bundle_path(tmp.path(), "A");
        fs::write(&bundle, b"not a zip").unwrap();
        let chapters = ["1".to_string()];
        let counts = HashMap::new();
        assert!(update_bundle(tmp.path(), "A", &chapters, &chapters, &counts, KOBO).is_err());
        assert_eq!(fs::read(&bundle).unwrap(), b"not a zip");
    }
}
