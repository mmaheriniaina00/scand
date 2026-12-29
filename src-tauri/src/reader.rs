//! Turns downloaded images into pages the size of an e-reader screen.
//!
//! Some sites glue several pages into one long strip. Strips are cut back at the joints when
//! their height is a whole number of pages, otherwise in the blank rows between panels. Each
//! page is then trimmed, scaled and centred.

use fast_image_resize::{ResizeOptions, Resizer};
use image::{
    DynamicImage, GenericImage, GrayImage, ImageReader, Limits, Rgb, RgbImage, Rgba, RgbaImage,
    codecs::jpeg::JpegEncoder, imageops,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufRead, BufReader, Seek},
    ops::Range,
    path::{Path, PathBuf},
    thread,
};

const QUALITY: u8 = 88;
/// White kept around trimmed pages, in screen pixels.
const MARGIN: u32 = 16;
/// Trimmed pages are enlarged at most this much, so a lone small panel stays small.
const MAX_ZOOM: f64 = 1.35;
/// Height over width of a manga page.
const PAGE_RATIOS: Range<f64> = 1.3..1.6;
/// Higher than this, an image holds more than one page.
const STRIP_RATIO: f64 = 2.0;
/// Strips decoded to check that a page height read from the image sizes is real.
const SAMPLES: usize = 12;
/// Decoded strips take hundreds of megabytes: this also bounds memory.
const THREADS: usize = 4;
const MAX_DECODED_BYTES: u64 = 1 << 30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
}

/// Devices with the same screen share an entry. Names are in `src/api/labels.ts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reader {
    KoboNia,
    #[default]
    KoboClara,
    KoboLibra,
    KoboElipsa,
    KoboSage,
    Kindle,
    KindlePaperwhite11,
    KindlePaperwhite12,
    KindleScribe,
}

impl Reader {
    pub fn screen(self) -> Screen {
        let (width, height) = match self {
            Self::KoboNia => (758, 1024),
            Self::KoboClara | Self::Kindle => (1072, 1448),
            Self::KoboLibra | Self::KindlePaperwhite12 => (1264, 1680),
            Self::KoboElipsa => (1404, 1872),
            Self::KoboSage => (1440, 1920),
            Self::KindlePaperwhite11 => (1236, 1648),
            Self::KindleScribe => (1860, 2480),
        };
        Screen { width, height }
    }

    pub fn needs_pdf(self) -> bool {
        matches!(
            self,
            Self::Kindle | Self::KindlePaperwhite11 | Self::KindlePaperwhite12 | Self::KindleScribe
        )
    }
}

/// JPEG pages made from each image, in order, or `None` for an image that cannot be read.
pub fn fit_all(
    images: &[PathBuf],
    screen: Screen,
    mut each: impl FnMut(&Path, Option<Vec<Vec<u8>>>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let layout = Layout::of(images);
    for batch in images.chunks(THREADS) {
        let results = in_parallel(batch, |path| {
            let image = decode(path)?;
            fit(&image, &layout, screen)
        });
        for (path, pages) in batch.iter().zip(results) {
            each(path, pages)?;
        }
    }
    Ok(())
}

/// Whether an image is several pages glued one under the other. One that cannot be read is not.
pub fn is_strip(image: impl BufRead + Seek) -> bool {
    ImageReader::new(image)
        .with_guessed_format()
        .ok()
        .and_then(|reader| reader.into_dimensions().ok())
        .is_some_and(|(width, height)| f64::from(height) > STRIP_RATIO * f64::from(width))
}

/// A decoder that panics counts as an unreadable image.
fn in_parallel<T: Send>(
    paths: &[PathBuf],
    work: impl Fn(&Path) -> Option<T> + Sync,
) -> Vec<Option<T>> {
    thread::scope(|scope| {
        let work = &work;
        let threads: Vec<_> = paths
            .iter()
            .map(|path| scope.spawn(move || work(path)))
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().ok().flatten())
            .collect()
    })
}

fn open(path: &Path) -> Option<ImageReader<BufReader<File>>> {
    // The extension comes from the site and may be wrong
    let mut reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    Some(reader)
}

fn decode(path: &Path) -> Option<DynamicImage> {
    let image = open(path)?.decode().ok()?;
    if !image.color().has_alpha() {
        return Some(image);
    }
    let mut page = RgbaImage::from_pixel(image.width(), image.height(), Rgba([255; 4]));
    imageops::overlay(&mut page, &image.to_rgba8(), 0, 0);
    Some(DynamicImage::ImageRgba8(page))
}

fn fit(image: &DynamicImage, layout: &Layout, screen: Screen) -> Option<Vec<Vec<u8>>> {
    let gray = image.to_luma8();
    let cuts = layout
        .joints(&gray)
        .unwrap_or_else(|| gutters(&gray, screen));
    cuts.windows(2)
        .filter_map(|cut| place(image, &gray, cut[0]..cut[1], screen))
        .map(|page| {
            let mut jpeg = Vec::new();
            JpegEncoder::new_with_quality(&mut jpeg, QUALITY)
                .encode_image(&page)
                .ok()
                .map(|()| jpeg)
        })
        .collect()
}

/// What the images of a chapter have in common.
#[derive(Debug, Default)]
struct Layout {
    /// Height over width of the pages glued into strips, when they all share one.
    ratio: Option<f64>,
    /// Usual image width. Strips holding a double page are twice as wide.
    width: u32,
}

impl Layout {
    fn of(images: &[PathBuf]) -> Self {
        let sizes: Vec<_> = images
            .iter()
            .filter_map(|path| Some((path, open(path)?.into_dimensions().ok()?)))
            .collect();
        let width = most_common(sizes.iter().map(|(_, (width, _))| *width)).unwrap_or(0);
        let mut layout = Self { ratio: None, width };
        let Some(ratio) = page_ratio(sizes.iter().map(|(_, size)| *size)) else {
            return layout;
        };
        layout.ratio = Some(ratio);

        // Slices of a webtoon may have the size of whole pages by chance: look at the joints.
        let strips: Vec<PathBuf> = sizes
            .iter()
            .filter(|(_, (w, h))| !layout.is_wide(*w) && layout.half_pages(*w, *h) >= Some(4))
            .map(|(path, _)| path.to_path_buf())
            .take(SAMPLES)
            .collect();
        let (mut real, mut total) = (0, 0);
        for batch in strips.chunks(THREADS) {
            let checked = in_parallel(batch, |path| {
                let gray = decode(path)?.to_luma8();
                let cuts = layout.joints(&gray)?;
                let joints = &cuts[1..cuts.len() - 1];
                let real = joints.iter().filter(|y| is_joint(&gray, **y)).count();
                Some((real, joints.len()))
            });
            for (found, expected) in checked.into_iter().flatten() {
                real += found;
                total += expected;
            }
        }
        if real * 10 < total * 8 {
            layout.ratio = None;
        }
        layout
    }

    fn is_wide(&self, width: u32) -> bool {
        f64::from(width) > 1.5 * f64::from(self.width)
    }

    /// Height in half pages: a double page is as high as half a page of the same width.
    fn half_pages(&self, width: u32, height: u32) -> Option<usize> {
        let halves = f64::from(height) / (f64::from(width) * self.ratio? / 2.0);
        let whole = halves.round();
        (whole >= 1.0 && (halves - whole).abs() <= 0.03).then_some(whole as usize)
    }

    /// Where to cut a strip made of whole pages, both ends included.
    fn joints(&self, gray: &GrayImage) -> Option<Vec<u32>> {
        let (width, height) = gray.dimensions();
        let halves = self.half_pages(width, height)?;
        let at = |half: usize| (f64::from(height) * half as f64 / halves as f64).round() as u32;
        if halves.is_multiple_of(2) && !self.is_wide(width) {
            return Some((0..=halves).step_by(2).map(at).collect());
        }
        // Single and double pages mixed: cross as few fake joints as possible, then prefer
        // single pages. Each step holds its cost and the step before it.
        let mut best = vec![(0, 0)];
        for half in 1..=halves {
            let fake = half < halves && !is_joint(gray, at(half));
            let double = (best[half - 1].0 + 1, half - 1);
            let single = half.checked_sub(2).map(|from| (best[from].0, from));
            let (cost, from) = single.map_or(double, |single| single.min(double));
            best.push((cost + if fake { 3 } else { 0 }, from));
        }
        let mut cuts = vec![height];
        let mut half = halves;
        while half > 0 {
            half = best[half].1;
            cuts.push(at(half));
        }
        cuts.reverse();
        Some(cuts)
    }
}

fn most_common<T: Ord + Copy>(values: impl Iterator<Item = T>) -> Option<T> {
    let mut values: Vec<T> = values.collect();
    values.sort_unstable();
    values
        .chunk_by(|a, b| a == b)
        .max_by_key(|group| group.len())
        .map(|group| group[0])
}

/// The page shape that makes most images a whole number of pages high.
fn page_ratio(sizes: impl Iterator<Item = (u32, u32)>) -> Option<f64> {
    let sizes: Vec<_> = sizes.collect();
    let shapes = |(width, height): (u32, u32)| {
        let ratio = f64::from(height) / f64::from(width);
        (1..=11)
            .map(move |pages| ratio / f64::from(pages))
            .filter(|ratio| PAGE_RATIOS.contains(ratio))
    };
    let key = |ratio: f64| (ratio * 1000.0).round() as u32;
    let common = most_common(sizes.iter().flat_map(|size| shapes(*size)).map(key))?;
    let mut same: Vec<f64> = sizes
        .iter()
        .flat_map(|size| shapes(*size))
        .filter(|ratio| key(*ratio).abs_diff(common) <= 1)
        .collect();
    same.sort_unstable_by(f64::total_cmp);
    (same.len() * 2 > sizes.len()).then(|| same[same.len() / 2])
}

fn row(gray: &GrayImage, y: u32) -> &[u8] {
    let width = gray.width() as usize;
    &gray.as_raw()[y as usize * width..][..width]
}

/// Share of the pixels that stand out from the main tone of the row: 0 when it is blank.
fn busyness(row: &[u8]) -> f64 {
    let mut counts = [0_usize; 256];
    for pixel in row {
        counts[usize::from(*pixel)] += 1;
    }
    let mut seen = 0;
    let median = counts
        .iter()
        .position(|count| {
            seen += count;
            seen * 2 >= row.len()
        })
        .unwrap_or(0);
    let near: usize = counts[median.saturating_sub(24)..=(median + 24).min(255)]
        .iter()
        .sum();
    (row.len() - near) as f64 / row.len() as f64
}

const BLANK: f64 = 0.004;

/// Whether two pages meet at `y`: one of them ends in a margin, or the drawing breaks sharply.
fn is_joint(gray: &GrayImage, y: u32) -> bool {
    const REACH: u32 = 16;
    if y < REACH || y + REACH > gray.height() {
        return false;
    }
    let blank = |mut rows: Range<u32>| rows.all(|y| busyness(row(gray, y)) < BLANK);
    if blank(y - 6..y - 2) || blank(y + 2..y + 6) {
        return true;
    }
    let jump = |y: u32| {
        let pairs = row(gray, y).iter().zip(row(gray, y - 1)).step_by(4);
        let count = pairs.len() as f64;
        pairs.map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / count
    };
    let mut around: Vec<f64> = (y - REACH + 1..y + REACH).map(jump).collect();
    // Compression may blur the joint over a few rows
    let sharpest = around[REACH as usize - 4..REACH as usize + 3]
        .iter()
        .copied()
        .fold(0.0, f64::max);
    around.sort_unstable_by(f64::total_cmp);
    sharpest > 6.0 && sharpest > 3.0 * around[around.len() / 2] + 2.0
}

/// Cuts about one screen apart, in the blank rows between panels.
fn gutters(gray: &GrayImage, screen: Screen) -> Vec<u32> {
    let screenful = f64::from(gray.width()) * f64::from(screen.height) / f64::from(screen.width);
    let height = f64::from(gray.height());
    if height <= screenful * 1.15 {
        return vec![0, gray.height()];
    }
    // Averaging pixels hides compression noise
    let shrink = (gray.width() / 480).max(1);
    let small = imageops::thumbnail(
        gray,
        (gray.width() / shrink).max(1),
        (gray.height() / shrink).max(1),
    );
    let scale = height / f64::from(small.height());
    let busy: Vec<f64> = (0..small.height())
        .map(|y| busyness(row(&small, y)))
        .collect();

    // Middle and size of each blank band
    let mut bands = Vec::new();
    let mut start = 0;
    for band in busy.chunk_by(|a, b| (*a < BLANK) == (*b < BLANK)) {
        if band[0] < BLANK && band.len() >= 3 {
            let size = band.len() as f64 * scale;
            bands.push((start as f64 * scale + size / 2.0, size / screenful));
        }
        start += band.len();
    }

    let mut cuts = vec![0.0];
    let mut from = 0.0;
    while height - from > screenful * 1.15 {
        let screens = |y: f64| (y - from) / screenful;
        let reachable = bands
            .iter()
            .filter(|(y, _)| (0.35..=1.15).contains(&screens(*y)) && height - y > screenful * 0.1);
        // A wide band, close to one full screen
        let score =
            |(y, size): &(f64, f64)| (size / 0.06).min(1.0) - 1.2 * (screens(*y) - 1.0).abs();
        let next = reachable
            .max_by(|a, b| score(a).total_cmp(&score(b)))
            // Rather one page a bit too high than a cut through a drawing...
            .or_else(|| {
                bands
                    .iter()
                    .find(|(y, _)| (1.15..=2.0).contains(&screens(*y)))
            })
            .map(|(y, _)| *y);
        from = match next {
            Some(y) => y,
            None if screens(height) <= 2.0 => break,
            // ...unless it would be too small to read
            None => {
                let rows = (0..busy.len()).map(|y| (y as f64 * scale, busy[y]));
                rows.filter(|(y, _)| (0.6..=1.15).contains(&screens(*y)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(from + screenful, |(y, _)| y)
            }
        };
        cuts.push(from);
    }
    let mut cuts: Vec<u32> = cuts.into_iter().map(|y| y.round() as u32).collect();
    cuts.push(gray.height());
    cuts
}

/// The given rows without their margins, centred on a blank screen. `None` if they are blank.
fn place(
    image: &DynamicImage,
    gray: &GrayImage,
    rows: Range<u32>,
    screen: Screen,
) -> Option<DynamicImage> {
    let width = gray.width();
    // Black only when the page itself is surrounded by black
    let dark_edges = rows
        .clone()
        .flat_map(|y| [row(gray, y)[0], row(gray, y)[width as usize - 1]])
        .filter(|tone| *tone < 40)
        .count();
    let background: u8 = if dark_edges * 10 >= rows.len() * 2 * 8 {
        0
    } else {
        255
    };

    let mut in_columns = vec![0_u32; width as usize];
    let mut in_rows = Vec::with_capacity(rows.len());
    for y in rows.clone() {
        let mut count = 0_u32;
        for (pixel, column) in row(gray, y).iter().zip(&mut in_columns) {
            let ink = u32::from(pixel.abs_diff(background) > 40);
            count += ink;
            *column += ink;
        }
        in_rows.push(count);
    }
    // A few stray pixels are dust, not drawing
    let extent = |counts: &[u32]| {
        let first = counts.iter().position(|count| *count > 6)? as u32;
        let last = counts.iter().rposition(|count| *count > 6)? as u32;
        Some((first, last + 1 - first))
    };
    let (left, inner_width) = extent(&in_columns)?;
    let (top, inner_height) = extent(&in_rows)?;

    let full_width = left < 4 && left + inner_width + 4 > width;
    let margin = if full_width { 0 } else { MARGIN };
    let zoom = (f64::from(screen.width - 2 * margin) / f64::from(inner_width))
        .min(f64::from(screen.height - 2 * margin) / f64::from(inner_height))
        .min(MAX_ZOOM * f64::from(screen.width) / f64::from(width));
    let scaled = |size: u32| ((f64::from(size) * zoom).round() as u32).max(1);
    let mut drawing = DynamicImage::new(scaled(inner_width), scaled(inner_height), image.color());
    let crop = ResizeOptions::new().crop(
        left.into(),
        (rows.start + top).into(),
        inner_width.into(),
        inner_height.into(),
    );
    // Lanczos by default
    Resizer::new().resize(image, &mut drawing, &crop).ok()?;
    let drawing = drawing.into_rgb8();

    let mut page = RgbImage::from_pixel(screen.width, screen.height, Rgb([background; 3]));
    page.copy_from(
        &drawing,
        (screen.width - drawing.width()) / 2,
        (screen.height - drawing.height()) / 2,
    )
    .ok()?;
    Some(DynamicImage::ImageRgb8(page))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    const SCREEN: Screen = Screen {
        width: 100,
        height: 140,
    };

    fn fill(image: &mut GrayImage, x: Range<u32>, y: Range<u32>, tone: u8) {
        for y in y {
            for x in x.clone() {
                image.put_pixel(x, y, Luma([tone]));
            }
        }
    }

    /// Drawing without blank rows nor sharp breaks: slanted soft waves.
    fn drawing(width: u32, height: u32, shift: u32) -> GrayImage {
        GrayImage::from_fn(width, height, |x, y| {
            let wave = f64::from(x * 3 + y + shift * 97) / 25.0;
            Luma([(128.0 + 100.0 * wave.sin()) as u8])
        })
    }

    fn save(images: &[GrayImage]) -> (tempfile::TempDir, Vec<PathBuf>) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = images.iter().enumerate().map(|(i, image)| {
            let path = tmp.path().join(format!("{i:03}.png"));
            image.save(&path).unwrap();
            path
        });
        let paths = paths.collect();
        (tmp, paths)
    }

    fn glued(pages: u32) -> GrayImage {
        let mut strip = GrayImage::new(200, 280 * pages);
        for page in 0..pages {
            let part = drawing(200, 280, page);
            strip.copy_from(&part, 0, 280 * page).unwrap();
        }
        strip
    }

    #[test]
    fn device_ids_match_the_interface() {
        let api = include_str!("../../src/api/labels.ts");
        for reader in [
            Reader::KoboNia,
            Reader::KoboClara,
            Reader::KoboLibra,
            Reader::KoboElipsa,
            Reader::KoboSage,
            Reader::Kindle,
            Reader::KindlePaperwhite11,
            Reader::KindlePaperwhite12,
            Reader::KindleScribe,
        ] {
            let id = serde_json::to_string(&reader).unwrap();
            assert!(api.contains(&format!("[{id}, ")), "{id}");
            assert_eq!(reader.needs_pdf(), id.contains("kindle"));
        }
    }

    #[test]
    fn glued_pages_are_cut_at_the_joints() {
        let strips = [glued(3), glued(2), glued(4)];
        let (_tmp, paths) = save(&strips);
        let layout = Layout::of(&paths);
        assert_eq!(layout.joints(&strips[0]).unwrap(), [0, 280, 560, 840]);
        assert_eq!(layout.joints(&strips[1]).unwrap(), [0, 280, 560]);
    }

    #[test]
    fn double_page_in_a_wide_strip_stays_whole() {
        // Single, double, single: twice as wide as the other strips
        let mut wide = GrayImage::new(400, 1400);
        let parts = [(0, 560), (560, 280), (840, 560)];
        for (i, (y, height)) in parts.into_iter().enumerate() {
            let part = drawing(400, height, i as u32);
            wide.copy_from(&part, 0, y).unwrap();
        }
        let strips = [glued(2), glued(3), wide];
        let (_tmp, paths) = save(&strips);
        let layout = Layout::of(&paths);
        assert_eq!(layout.joints(&strips[2]).unwrap(), [0, 560, 840, 1400]);
    }

    #[test]
    fn webtoon_slices_are_not_taken_for_pages() {
        let slices = [drawing(200, 600, 0), drawing(200, 600, 1)];
        let (_tmp, paths) = save(&slices);
        assert_eq!(Layout::of(&paths).ratio, None);
    }

    #[test]
    fn other_strips_are_cut_between_panels() {
        let mut strip = GrayImage::from_pixel(200, 1000, Luma([255]));
        let panels = [10..240, 260..500, 520..790, 810..990];
        for panel in panels.clone() {
            fill(&mut strip, 10..190, panel, 60);
        }
        let cuts = gutters(&strip, SCREEN);
        assert!(cuts.len() > 3, "{cuts:?}");
        for cut in &cuts[1..cuts.len() - 1] {
            assert!(!panels.iter().any(|p| p.contains(cut)), "{cuts:?}");
        }
    }

    #[test]
    fn strip_without_gutter_never_gives_an_unreadable_page() {
        let cuts = gutters(&drawing(200, 3000, 0), SCREEN);
        assert!(cuts.windows(2).all(|c| c[1] > c[0] && c[1] - c[0] <= 560));
    }

    #[test]
    fn page_is_centred_and_blank_one_dropped() {
        let mut page = GrayImage::from_pixel(200, 280, Luma([255]));
        assert!(
            fit(&page.clone().into(), &Layout::default(), SCREEN).is_some_and(|p| p.is_empty())
        );
        fill(&mut page, 60..195, 20..250, 0);
        let placed = place(&page.clone().into(), &page, 0..280, SCREEN).unwrap();
        assert_eq!((placed.width(), placed.height()), (100, 140));
        let placed = placed.to_luma8();
        let ink: Vec<u32> = (0..100)
            .filter(|x| placed.get_pixel(*x, 70)[0] < 128)
            .collect();
        let (left, right) = (ink[0], 99 - ink[ink.len() - 1]);
        assert!(left.abs_diff(right) <= 1, "{left} {right}");
    }
}
