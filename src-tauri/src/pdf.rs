//! Minimal PDF writer, one image per page: Kindles do not open CBZ files.

use image::{DynamicImage, codecs::jpeg::JpegEncoder};
use std::io::{self, Write};

/// Points per pixel at 300 dpi, the density of most e-readers.
const SCALE: f64 = 72.0 / 300.0;
const CATALOG: usize = 1;
const PAGES: usize = 2;
const INFO: usize = 3;

struct Output<W> {
    inner: W,
    written: u64,
    /// Position of each object; object numbers start at 1.
    offsets: Vec<u64>,
}

impl<W: Write> Output<W> {
    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.inner.write_all(bytes)?;
        self.written += bytes.len() as u64;
        Ok(())
    }

    fn object(&mut self, number: usize, body: &[&[u8]]) -> io::Result<()> {
        if self.offsets.len() < number {
            self.offsets.resize(number, 0);
        }
        self.offsets[number - 1] = self.written;
        self.put(format!("{number} 0 obj\n").as_bytes())?;
        for part in body {
            self.put(part)?;
        }
        self.put(b"\nendobj\n")
    }
}

/// Images are read one at a time: a whole book does not fit in memory.
pub fn write(
    out: impl Write,
    title: &str,
    images: impl Iterator<Item = io::Result<Vec<u8>>>,
) -> io::Result<()> {
    let mut out = Output {
        inner: out,
        written: 0,
        offsets: Vec::new(),
    };
    // The second line marks the file as binary
    out.put(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n")?;

    let mut kids = String::new();
    let mut count = 0;
    for image in images {
        let (page, content, picture) = (4 + count * 3, 5 + count * 3, 6 + count * 3);
        let (jpeg, info) = as_jpeg(image?)?;
        let color = if info.components == 1 {
            "DeviceGray"
        } else {
            "DeviceRGB"
        };
        let (width, height) = (
            f64::from(info.width) * SCALE,
            f64::from(info.height) * SCALE,
        );
        let page_body = format!(
            "<</Type/Page/Parent {PAGES} 0 R/MediaBox[0 0 {width:.2} {height:.2}]\
             /Resources<</XObject<</I {picture} 0 R>>>>/Contents {content} 0 R>>"
        );
        out.object(page, &[page_body.as_bytes()])?;
        let draw = format!("q {width:.2} 0 0 {height:.2} 0 0 cm /I Do Q");
        let draw = format!("<</Length {}>>stream\n{draw}\nendstream", draw.len());
        out.object(content, &[draw.as_bytes()])?;
        let header = format!(
            "<</Type/XObject/Subtype/Image/Width {}/Height {}/ColorSpace/{color}\
             /BitsPerComponent 8/Filter/DCTDecode/Length {}>>stream\n",
            info.width,
            info.height,
            jpeg.len()
        );
        out.object(picture, &[header.as_bytes(), &jpeg, b"\nendstream"])?;
        kids.push_str(&format!("{page} 0 R "));
        count += 1;
    }

    let title: String = title.encode_utf16().map(|c| format!("{c:04X}")).collect();
    let info = format!("<</Title<FEFF{title}>/Producer(scand)>>");
    let pages = format!("<</Type/Pages/Count {count}/Kids[{kids}]>>");
    let catalog = format!("<</Type/Catalog/Pages {PAGES} 0 R>>");
    out.object(CATALOG, &[catalog.as_bytes()])?;
    out.object(PAGES, &[pages.as_bytes()])?;
    out.object(INFO, &[info.as_bytes()])?;

    let start = out.written;
    let size = out.offsets.len() + 1;
    let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &out.offsets {
        table.push_str(&format!("{offset:010} 00000 n \n"));
    }
    table.push_str(&format!(
        "trailer\n<</Size {size}/Root {CATALOG} 0 R/Info {INFO} 0 R>>\nstartxref\n{start}\n%%EOF\n"
    ));
    out.put(table.as_bytes())?;
    out.inner.flush()
}

#[derive(Debug, PartialEq)]
struct JpegInfo {
    width: u16,
    height: u16,
    components: u8,
}

/// Grey and RGB JPEG files go in as they are, anything else is converted. An unreadable image
/// becomes a blank page, so that the gap shows.
fn as_jpeg(image: Vec<u8>) -> io::Result<(Vec<u8>, JpegInfo)> {
    if let Some(info) = jpeg_info(&image).filter(|info| matches!(info.components, 1 | 3)) {
        return Ok((image, info));
    }
    let decoded = image::load_from_memory(&image).map_or_else(
        |_| {
            let mut blank = DynamicImage::new_rgb8(600, 800);
            blank.invert();
            blank
        },
        |image| image.into_rgb8().into(),
    );
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 88)
        .encode_image(&decoded)
        .map_err(io::Error::other)?;
    let info = jpeg_info(&jpeg).ok_or_else(|| io::Error::other("JPEG invalide"))?;
    Ok((jpeg, info))
}

/// Reads the frame header, the only part of a JPEG file that a PDF repeats.
fn jpeg_info(bytes: &[u8]) -> Option<JpegInfo> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    loop {
        let segment = bytes.get(at..)?;
        let [0xFF, marker, a, b, ..] = *segment else {
            return None;
        };
        if marker == 0xFF {
            at += 1;
            continue;
        }
        // Frame headers are C0 to CF, except three other tables
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let frame = segment.get(4..10)?;
            return (frame[0] == 8).then(|| JpegInfo {
                height: u16::from_be_bytes([frame[1], frame[2]]),
                width: u16::from_be_bytes([frame[3], frame[4]]),
                components: frame[5],
            });
        }
        at += 2 + usize::from(u16::from_be_bytes([a, b]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GrayImage, ImageFormat, RgbImage};

    fn encode(image: impl Into<DynamicImage>, format: ImageFormat) -> Vec<u8> {
        let mut bytes = io::Cursor::new(Vec::new());
        image.into().write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn jpeg_header_is_read() {
        let info = |bytes: &[u8]| jpeg_info(bytes).map(|i| (i.width, i.height, i.components));
        let gray = encode(GrayImage::new(30, 40), ImageFormat::Jpeg);
        let rgb = encode(RgbImage::new(50, 20), ImageFormat::Jpeg);
        assert_eq!(info(&gray), Some((30, 40, 1)));
        assert_eq!(info(&rgb), Some((50, 20, 3)));
        assert_eq!(info(&rgb[..8]), None);
        assert_eq!(info(b"x"), None);
    }

    #[test]
    fn every_image_gets_a_page_and_offsets_are_right() {
        let images = [
            encode(RgbImage::new(100, 200), ImageFormat::Jpeg),
            encode(RgbImage::new(10, 20), ImageFormat::Png),
            b"unreadable".to_vec(),
        ];
        let mut pdf = Vec::new();
        write(&mut pdf, "Été", images.into_iter().map(Ok)).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 3/Kids[4 0 R 7 0 R 10 0 R ]"));
        assert!(text.contains("/MediaBox[0 0 24.00 48.00]"));
        assert!(text.contains("<FEFF00C9007400E9>"));

        let table = &text[text.rfind("xref\n0 ").unwrap()..];
        let offsets: Vec<usize> = table
            .lines()
            .filter_map(|line| line.strip_suffix(" 00000 n ")?.parse().ok())
            .collect();
        assert_eq!(offsets.len(), 12);
        for (index, offset) in offsets.into_iter().enumerate() {
            assert!(pdf[offset..].starts_with(format!("{} 0 obj", index + 1).as_bytes()));
        }
    }
}
