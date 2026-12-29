//! On-disk layout of downloads. Chapter numbers are padded so that whole chapters
//! list in order everywhere, even without natural sorting:
//!
//! ```text
//! <output>/One Piece/One Piece c0012.cbz
//! <output>/One Piece/One Piece c0012/001.jpg
//! <output>/One Piece/One Piece.cbz            all chapters in one file, when asked for
//! <output>/One Piece/One Piece c0012.pdf      copy of the CBZ next to it, for Kindles
//! ```

use crate::{
    pdf,
    reader::{self, Reader},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::{self, BufReader, BufWriter},
    path::{Path, PathBuf},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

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

/// The CBZ holding every chapter of a book.
pub fn bundle_path(output: &Path, title: &str) -> PathBuf {
    book_dir(output, title).join(format!("{}.cbz", safe_name(title)))
}

/// "One Piece c0012 p001.jpg". Flat rather than in folders: a space sorts before the `.`
/// of "c0012.5", a `/` does not.
fn bundled_name(chapter_name: &str, image: &str) -> String {
    format!("{chapter_name} p{}", image.replace(['/', ' '], "_"))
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

fn scan_images(dir: &Path, expected: Option<&usize>) -> Option<OnDisk> {
    let found = images_in(dir).ok()?.len();
    match expected {
        _ if found == 0 => None,
        Some(expected) if found >= *expected => Some(OnDisk::Done),
        _ => Some(OnDisk::Partial),
    }
}

/// Pages are cut and scaled for `reader`, with a PDF next to the CBZ if it needs one.
pub fn create_cbz(images_dir: &Path, target: &Path, reader: Reader) -> io::Result<()> {
    write_zip(target, |zip| {
        add_images(zip, images_dir, reader, str::to_string)
    })?;
    add_pdf(target, reader)
}

fn add_pdf(cbz: &Path, reader: Reader) -> io::Result<()> {
    if !reader.needs_pdf() {
        return Ok(());
    }
    write_pdf(cbz).map_err(|e| io::Error::other(format!("CBZ créé, mais pas le PDF ({e})")))
}

fn write_pdf(cbz: &Path) -> io::Result<()> {
    let title = cbz.file_stem().unwrap_or_default().to_string_lossy();
    let mut archive = open_zip(cbz)?;
    write_file(&cbz.with_extension("pdf"), |file| {
        let images = (0..archive.len()).map(|index| {
            let mut image = Vec::new();
            io::copy(
                &mut archive.by_index(index).map_err(io::Error::other)?,
                &mut image,
            )?;
            Ok(image)
        });
        let mut file = BufWriter::new(file);
        pdf::write(&mut file, &title, images)?;
        file.into_inner().map_err(io::Error::other)
    })
}

/// Writes next to the target then renames, so an interrupted run never leaves a truncated file.
fn write_file(target: &Path, fill: impl FnOnce(File) -> io::Result<File>) -> io::Result<()> {
    let partial = target.with_added_extension("part");
    let result = File::create(&partial)
        .and_then(fill)
        .and_then(|file| file.sync_all())
        .and_then(|()| fs::rename(&partial, target));
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

fn write_zip(
    target: &Path,
    fill: impl FnOnce(&mut ZipWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    write_file(target, |file| {
        let mut zip = ZipWriter::new(file);
        fill(&mut zip)?;
        zip.finish().map_err(io::Error::other)
    })
}

fn add_images(
    zip: &mut ZipWriter<File>,
    dir: &Path,
    reader: Reader,
    rename: impl Fn(&str) -> String,
) -> io::Result<()> {
    // Images are already compressed
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut add = |name: &str, content: &mut dyn io::Read| {
        zip.start_file(rename(name), options)
            .map_err(io::Error::other)?;
        io::copy(content, zip).map(|_| ())
    };
    let add_image = |image: &Path, pages: Option<Vec<Vec<u8>>>| {
        let name = image.file_name().unwrap_or_default().to_string_lossy();
        // An image that cannot be converted is better than a missing one
        let Some(pages) = pages else {
            return add(&name, &mut File::open(image)?);
        };
        let stem = image.file_stem().unwrap_or_default().to_string_lossy();
        for (index, page) in pages.iter().enumerate() {
            add(
                &format!("{stem}-{:02}.jpg", index + 1),
                &mut page.as_slice(),
            )?;
        }
        Ok(())
    };
    reader::fit_all(&images_in(dir)?, reader.screen(), add_image)
}

type Archive = ZipArchive<BufReader<File>>;
/// Entry positions in the bundle, by chapter name.
type Entries = BTreeMap<String, Vec<usize>>;

fn open_zip(path: &Path) -> io::Result<Archive> {
    ZipArchive::new(BufReader::new(File::open(path)?))
        .map_err(|e| io::Error::other(format!("{} est illisible ({e})", path.display())))
}

/// The bundle and its entries grouped by chapter name, or `None` when there is no bundle yet.
/// Entries scand did not write form a group of their own.
fn open_bundle(path: &Path) -> io::Result<Option<(Archive, Entries)>> {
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
                    add_images(zip, dir, reader, |name| bundled_name(chapter, name))?;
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

    const KOBO: Reader = Reader::KoboClara;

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
        create_cbz(&dir, &cbz, KOBO).unwrap();
        let zip = zip::ZipArchive::new(File::open(&cbz).unwrap()).unwrap();
        let names: Vec<_> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
        assert_eq!(names, ["001.webp", "002.jpg"]);
        assert!(!cbz.with_added_extension("part").exists());
    }

    #[test]
    fn cbz_for_a_reader_holds_screen_sized_pages_and_unreadable_images() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("images");
        fs::create_dir_all(&dir).unwrap();
        let page = image::GrayImage::from_fn(200, 280, |x, y| image::Luma([(x ^ y) as u8]));
        page.save(dir.join("001.png")).unwrap();
        fs::write(dir.join("002.jpg"), b"x").unwrap();
        let cbz = tmp.path().join("a.cbz");
        create_cbz(&dir, &cbz, KOBO).unwrap();
        assert!(!tmp.path().join("a.pdf").exists());
        let mut zip = open_zip(&cbz).unwrap();
        let names: Vec<_> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
        assert_eq!(names, ["001-01.jpg", "002.jpg"]);
        let mut bytes = Vec::new();
        io::copy(&mut zip.by_index(0).unwrap(), &mut bytes).unwrap();
        let page = image::load_from_memory(&bytes).unwrap();
        assert_eq!((page.width(), page.height()), (1072, 1448));

        create_cbz(&dir, &cbz, Reader::Kindle).unwrap();
        let pdf = fs::read(tmp.path().join("a.pdf")).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("/Count 2/"));
        assert!(!tmp.path().join("a.pdf.part").exists());
    }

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
