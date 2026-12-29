//! The pages of a downloaded chapter, to read them in the app.

use super::{
    bundle::open_bundle,
    cbz::{add_images, open_zip, write_zip},
    paths::{bundle_path, cbz_path, chapter_dir, chapter_name},
    scan::{OnDisk, images_in, is_finished_file, scan_images},
};
use crate::reader::{Screen, is_strip};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

/// Glued pages are cut for a screen of this size, close to that of a large e-reader.
const SCREEN: Screen = Screen {
    width: 1440,
    height: 1920,
};
/// Chapters kept once cut, so that turning back to one of them is quick.
const KEPT: usize = 5;
/// Folder of the cache holding the images of an archive while they are cut.
const EXTRACTED: &str = "extracted";

/// Where to find each page, in reading order.
#[derive(Debug, PartialEq)]
pub enum Pages {
    /// Names rather than positions: a download may rewrite the bundle in the meantime.
    Archive(PathBuf, Vec<String>),
    Images(Vec<PathBuf>),
}

impl Pages {
    /// `None` when the chapter is not completely on disk.
    fn find(
        output: &Path,
        title: &str,
        chapter: &str,
        page_count: Option<&usize>,
    ) -> io::Result<Option<Self>> {
        let cbz = cbz_path(output, title, chapter);
        if is_finished_file(&cbz) {
            return Self::in_archive(cbz).map(Some);
        }
        let bundle = bundle_path(output, title);
        if let Some((archive, mut chapters)) = open_bundle(&bundle)?
            && let Some(entries) = chapters.remove(&chapter_name(title, chapter))
        {
            let names = entries
                .into_iter()
                .filter_map(|index| archive.name_for_index(index))
                .map(|name| name.map(|name| name.into_owned()))
                .collect::<Result<_, _>>()
                .map_err(io::Error::other)?;
            return Ok(Some(Self::Archive(bundle, names)));
        }
        let dir = chapter_dir(output, title, chapter);
        if scan_images(&dir, page_count) == Some(OnDisk::Done) {
            return images_in(&dir).map(|images| Some(Self::Images(images)));
        }
        Ok(None)
    }

    fn in_archive(path: PathBuf) -> io::Result<Self> {
        let names = open_zip(&path)?
            .file_names()
            .filter(|name| !name.as_ref().is_ok_and(|name| name.ends_with('/')))
            .map(|name| name.map(|name| name.into_owned()))
            .collect::<Result<_, _>>()
            .map_err(io::Error::other)?;
        Ok(Self::Archive(path, names))
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Archive(_, names) => names.len(),
            Self::Images(paths) => paths.len(),
        }
    }

    /// `page` starts at 1.
    pub fn read(&self, page: usize) -> io::Result<Vec<u8>> {
        let index = page.wrapping_sub(1);
        let missing = || io::Error::from(io::ErrorKind::NotFound);
        match self {
            Self::Archive(path, names) => {
                let name = names.get(index).ok_or_else(missing)?;
                let mut image = Vec::new();
                let mut archive = open_zip(path)?;
                let mut entry = archive.by_name(name).map_err(io::Error::other)?;
                io::copy(&mut entry, &mut image)?;
                Ok(image)
            }
            Self::Images(paths) => fs::read(paths.get(index).ok_or_else(missing)?),
        }
    }

    fn any_strip(&self) -> io::Result<bool> {
        match self {
            Self::Archive(path, names) => {
                let mut archive = open_zip(path)?;
                for name in names {
                    let mut entry = archive.by_name(name).map_err(io::Error::other)?;
                    let mut image = Vec::new();
                    io::copy(&mut entry, &mut image)?;
                    if is_strip(io::Cursor::new(image)) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Self::Images(paths) => Ok(paths.iter().any(|path| {
                fs::File::open(path).is_ok_and(|file| is_strip(io::BufReader::new(file)))
            })),
        }
    }

    fn modified(&self) -> io::Result<SystemTime> {
        let path = match self {
            Self::Archive(path, _) => Some(path.as_path()),
            Self::Images(paths) => paths.first().and_then(|path| path.parent()),
        };
        path.ok_or(io::ErrorKind::NotFound)?.metadata()?.modified()
    }
}

/// The pages of a complete chapter, or `None` when it is not on disk. Images made of several
/// pages glued together are cut first, which takes a few seconds, and kept in `cache`.
pub fn open_chapter(
    output: &Path,
    title: &str,
    chapter: &str,
    page_count: Option<&usize>,
    cache: &Path,
) -> io::Result<Option<Pages>> {
    let Some(pages) = Pages::find(output, title, chapter, page_count)? else {
        return Ok(None);
    };
    let cut = cache.join(format!("{}.cbz", chapter_name(title, chapter)));
    let modified = pages.modified()?;
    let is_cut = || {
        is_finished_file(&cut)
            && cut
                .metadata()
                .and_then(|cut| cut.modified())
                .is_ok_and(|cut| cut > modified)
    };
    if !is_cut() {
        if !pages.any_strip()? {
            return Ok(Some(pages));
        }
        // One at a time: it takes a lot of memory, and the same chapter may be asked for twice
        static CUTTING: Mutex<()> = Mutex::new(());
        let _guard = CUTTING.lock().unwrap_or_else(PoisonError::into_inner);
        if !is_cut() {
            cut_strips(&pages, &cut, cache)?;
        }
    }
    Pages::in_archive(cut).map(Some)
}

fn cut_strips(pages: &Pages, target: &Path, cache: &Path) -> io::Result<()> {
    fs::create_dir_all(cache)?;
    tidy(cache)?;
    let write = |dir: &Path| write_zip(target, |zip| add_images(zip, dir, SCREEN, str::to_string));
    match pages {
        Pages::Images(paths) => write(paths[0].parent().expect("images are in a folder")),
        Pages::Archive(..) => {
            let dir = cache.join(EXTRACTED);
            let result = extract(pages, &dir).and_then(|()| write(&dir));
            let _ = fs::remove_dir_all(&dir);
            result
        }
    }
}

fn extract(pages: &Pages, dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    for page in 1..=pages.len() {
        // The format is guessed from the content
        fs::write(dir.join(format!("{page:04}.jpg")), pages.read(page)?)?;
    }
    Ok(())
}

/// Makes room for one more chapter, and removes what an interrupted run left.
fn tidy(cache: &Path) -> io::Result<()> {
    let extracted = cache.join(EXTRACTED);
    if extracted.exists() {
        fs::remove_dir_all(extracted)?;
    }
    let mut chapters = Vec::new();
    for entry in fs::read_dir(cache)? {
        let path = entry?.path();
        if is_finished_file(&path) {
            chapters.push((path.metadata()?.modified()?, path));
        } else {
            fs::remove_file(path)?;
        }
    }
    chapters.sort();
    for (_, path) in chapters.iter().rev().skip(KEPT - 1) {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        files::{create_cbz, update_bundle},
        reader::Reader,
    };
    use std::collections::HashMap;

    /// A chapter folder holding one image of this height per entry, 200 pixels wide.
    fn chapter(output: &Path, chapter: &str, heights: &[u32]) -> PathBuf {
        let dir = chapter_dir(output, "A", chapter);
        fs::create_dir_all(&dir).unwrap();
        for (i, height) in heights.iter().enumerate() {
            image::GrayImage::from_fn(200, *height, |x, y| image::Luma([(x ^ y) as u8]))
                .save(dir.join(format!("{:03}.png", i + 1)))
                .unwrap();
        }
        dir
    }

    #[test]
    fn a_chapter_is_read_from_its_cbz_the_bundle_or_its_images() {
        let tmp = tempfile::tempdir().unwrap();
        let (out, cache) = (tmp.path(), tmp.path().join("cache"));
        let open = |chapter: &str, count: usize| {
            open_chapter(out, "A", chapter, Some(&count), &cache).unwrap()
        };
        assert_eq!(open("1", 2), None);

        let dir = chapter(out, "1", &[280, 281]);
        let second = fs::read(dir.join("002.png")).unwrap();
        assert_eq!(open("1", 3), None);
        let pages = open("1", 2).unwrap();
        assert_eq!((pages.len(), pages.read(2).unwrap()), (2, second));
        assert!(pages.read(0).is_err() && pages.read(3).is_err());

        let ids = ["1".to_string()];
        update_bundle(out, "A", &ids, &ids, &HashMap::new(), Reader::KoboClara).unwrap();
        let bundled = open("1", 2).unwrap();
        assert!(matches!(&bundled, Pages::Archive(path, _) if *path == bundle_path(out, "A")));
        assert!(bundled.read(2).is_ok());

        let cbz = cbz_path(out, "A", "1");
        create_cbz(&dir, &cbz, Reader::KoboClara).unwrap();
        let single = open("1", 2).unwrap();
        assert!(matches!(&single, Pages::Archive(path, _) if *path == cbz));
        // Nothing had to be cut
        assert!(!cache.exists());
    }

    #[test]
    fn glued_pages_are_cut_once_and_kept_for_later() {
        let tmp = tempfile::tempdir().unwrap();
        let (out, cache) = (tmp.path(), tmp.path().join("cache"));
        chapter(out, "1", &[560, 840]);
        let open = || {
            open_chapter(out, "A", "1", None, &cache)
                .unwrap()
                .map(|pages| pages.len())
        };
        // Without a page count, the chapter may be incomplete
        assert_eq!(open(), None);
        let cbz = cbz_path(out, "A", "1");
        write_zip(&cbz, |zip| {
            for name in ["001.png", "002.png"] {
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .map_err(io::Error::other)?;
                let image = chapter_dir(out, "A", "1").join(name);
                io::copy(&mut fs::File::open(image)?, zip)?;
            }
            Ok(())
        })
        .unwrap();

        assert!(open() > Some(2));
        let cut = cache.join("A c0001.cbz");
        let written = cut.metadata().unwrap().modified().unwrap();
        assert!(open() > Some(2));
        assert_eq!(cut.metadata().unwrap().modified().unwrap(), written);
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
    }

    #[test]
    fn only_the_latest_cut_chapters_are_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let path = |name: &str| tmp.path().join(name);
        for i in 0..KEPT + 1 {
            fs::write(path(&format!("{i}.cbz")), b"x").unwrap();
            let file = fs::File::options()
                .append(true)
                .open(path(&format!("{i}.cbz")))
                .unwrap();
            let age = std::time::Duration::from_secs(100 - i as u64);
            file.set_modified(SystemTime::now() - age).unwrap();
        }
        fs::write(path("9.cbz.part"), b"x").unwrap();
        fs::create_dir(path(EXTRACTED)).unwrap();
        fs::write(path(EXTRACTED).join("0001.jpg"), b"x").unwrap();

        tidy(tmp.path()).unwrap();
        assert!(!path("1.cbz").exists() && path("2.cbz").exists());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), KEPT - 1);
    }
}
