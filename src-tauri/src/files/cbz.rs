//! Writes the CBZ of a chapter, and the PDF that goes with it on a Kindle.

use super::scan::images_in;
use crate::{
    pdf,
    reader::{self, Reader, Screen},
};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter},
    path::Path,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(super) type Archive = ZipArchive<BufReader<File>>;

/// Pages are cut and scaled for `reader`, with a PDF next to the CBZ if it needs one.
pub fn create_cbz(images_dir: &Path, target: &Path, reader: Reader) -> io::Result<()> {
    write_zip(target, |zip| {
        add_images(zip, images_dir, reader.screen(), str::to_string)
    })?;
    add_pdf(target, reader)
}

pub(super) fn add_pdf(cbz: &Path, reader: Reader) -> io::Result<()> {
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

pub(super) fn write_zip(
    target: &Path,
    fill: impl FnOnce(&mut ZipWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    write_file(target, |file| {
        let mut zip = ZipWriter::new(file);
        fill(&mut zip)?;
        zip.finish().map_err(io::Error::other)
    })
}

pub(super) fn add_images(
    zip: &mut ZipWriter<File>,
    dir: &Path,
    screen: Screen,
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
    reader::fit_all(&images_in(dir)?, screen, add_image)
}

pub(super) fn open_zip(path: &Path) -> io::Result<Archive> {
    ZipArchive::new(BufReader::new(File::open(path)?))
        .map_err(|e| io::Error::other(format!("{} est illisible ({e})", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::paths::{cbz_path, chapter_dir};

    const KOBO: Reader = Reader::KoboClara;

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
}
