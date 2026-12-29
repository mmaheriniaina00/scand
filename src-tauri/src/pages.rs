//! Pages of the chapter being read, served to the UI as
//! `page://localhost/<book URL>?chapter=12&page=3&width=<pixels>&height=<pixels>`.
//!
//! Like covers, they are scaled here to the size they are shown at: WebKit skips pixels when it
//! shrinks an image, which ruins screentones.

use crate::{scheme::respond, state::App};
use fast_image_resize::Resizer;
use image::{DynamicImage, codecs::jpeg::JpegEncoder};
use percent_encoding::percent_decode_str;
use std::{borrow::Cow, collections::HashMap};
use tauri::{
    AppHandle, Manager,
    http::{Request, Response, Uri},
};

pub const SCHEME: &str = "page";

const QUALITY: u8 = 92;
/// Larger than any screen: only there to bound memory.
const MAX_SIDE: u32 = 8000;

#[derive(Debug, PartialEq)]
struct Wanted {
    book_url: String,
    chapter: String,
    page: usize,
    /// The page is made as large as this box allows.
    bounds: (u32, u32),
}

impl Wanted {
    fn parse(uri: &Uri) -> Option<Self> {
        let path = uri.path().trim_start_matches('/');
        let query = uri.query()?.as_bytes();
        let query: HashMap<Cow<str>, Cow<str>> = url::form_urlencoded::parse(query).collect();
        let side = |name| {
            let side: u32 = query.get(name)?.parse().ok()?;
            Some(side.clamp(1, MAX_SIDE))
        };
        Some(Self {
            book_url: percent_decode_str(path).decode_utf8().ok()?.into_owned(),
            chapter: query.get("chapter")?.to_string(),
            page: query.get("page")?.parse().ok()?,
            bounds: (side("width")?, side("height")?),
        })
    }
}

pub async fn serve(handle: AppHandle, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let page = async {
        let wanted = Wanted::parse(request.uri()).ok_or("Adresse de page invalide.")?;
        let pages = handle
            .state::<App>()
            .opened_chapter(&wanted.book_url, &wanted.chapter)
            .ok_or("Ce chapitre n'est pas ouvert.")?;
        tauri::async_runtime::spawn_blocking(move || {
            let image = pages.read(wanted.page).map_err(|e| e.to_string())?;
            scale(&image, wanted.bounds).ok_or_else(|| "Image illisible.".to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    };
    respond("image/jpeg", page.await)
}

/// The whole image as a JPEG, as large as possible within `bounds`.
fn scale(bytes: &[u8], bounds: (u32, u32)) -> Option<Vec<u8>> {
    let image = image::load_from_memory(bytes).ok()?;
    let image = if image.color().has_color() {
        DynamicImage::ImageRgb8(image.into_rgb8())
    } else {
        DynamicImage::ImageLuma8(image.into_luma8())
    };
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let zoom = (f64::from(bounds.0) / width).min(f64::from(bounds.1) / height);
    let side = |length: f64, bound: u32| ((length * zoom).round() as u32).clamp(1, bound);
    let mut page = DynamicImage::new(side(width, bounds.0), side(height, bounds.1), image.color());
    // Lanczos by default
    Resizer::new().resize(&image, &mut page, None).ok()?;
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, QUALITY)
        .encode_image(&page)
        .ok()?;
    Some(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;
    use std::io::Cursor;

    #[test]
    fn address_names_a_page_and_a_size() {
        let parse = |uri: &str| Wanted::parse(&uri.parse().unwrap());
        let book = "page://localhost/https%3A%2F%2Flelscan.net%2Fone-piece";
        assert_eq!(
            parse(&format!(
                "{book}?chapter=1000.5&page=3&width=700&height=99999"
            )),
            Some(Wanted {
                book_url: "https://lelscan.net/one-piece".into(),
                chapter: "1000.5".into(),
                page: 3,
                bounds: (700, MAX_SIDE),
            })
        );
        assert_eq!(parse(&format!("{book}?chapter=1&page=3")), None);
        assert_eq!(parse(book), None);
    }

    #[test]
    fn pages_fill_the_bounds_and_keep_their_shape() {
        let size = |width, height, bounds| {
            let mut file = Cursor::new(Vec::new());
            DynamicImage::new_rgba8(width, height)
                .write_to(&mut file, ImageFormat::Png)
                .unwrap();
            let page = image::load_from_memory(&scale(&file.into_inner(), bounds)?).unwrap();
            Some((page.width(), page.height()))
        };
        assert_eq!(size(1000, 1500, (900, 750)), Some((500, 750)));
        assert_eq!(size(100, 150, (900, 750)), Some((500, 750)));
        assert_eq!(size(3000, 1500, (900, 750)), Some((900, 450)));
        assert_eq!(scale(b"<html></html>", (900, 750)), None);
    }
}
