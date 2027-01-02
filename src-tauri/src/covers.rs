//! Covers, served to the UI as `cover://localhost/<book URL>?width=<pixels>`, cut to the shape of a
//! book unless `&whole` follows.
//!
//! The cache folder keeps them as the sites give them. They are scaled here to the size they are
//! shown at, because WebKit skips pixels when it shrinks an image a lot.

use crate::{
    cache,
    scheme::respond,
    sites::{Manga, Result},
    state::App,
};
use fast_image_resize::{ResizeOptions, Resizer};
use image::{DynamicImage, ImageFormat};
use percent_encoding::percent_decode_str;
use std::io::Cursor;
use tauri::{
    AppHandle, Manager,
    http::{Request, Response},
};
use tokio::fs;

pub const SCHEME: &str = "cover";

/// Width and height of a cover, as in `src/styles/_cover.scss`.
const RATIO: (u32, u32) = (5, 7);
const MAX_WIDTH: u32 = 1000;

pub async fn serve(handle: AppHandle, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let url = percent_decode_str(request.uri().path().trim_start_matches('/')).decode_utf8_lossy();
    let query = request.uri().query().unwrap_or_default();
    let (query, whole) = match query.strip_suffix("&whole") {
        Some(query) => (query, true),
        None => (query, false),
    };
    let width = query
        .strip_prefix("width=")
        .and_then(|width| width.parse().ok())
        .unwrap_or(MAX_WIDTH);
    // Without a cover, the UI shows the initial of the title
    respond("image/png", load(&handle, &url, width, whole).await)
}

/// The cover as a PNG.
async fn load(handle: &AppHandle, book_url: &str, width: u32, whole: bool) -> Result<Vec<u8>> {
    let manga = Manga::of(book_url)?;
    let path = cache::path(handle, "covers", &manga)?;

    let cached = fs::read(&path).await.ok();
    let is_cached = cached.is_some();
    let bytes = match cached {
        Some(bytes) => bytes,
        None => manga.fetch_cover(&handle.state::<App>().client).await?,
    };
    let scaled = scale(&bytes, width, whole).ok_or("Image illisible.")?;
    if !is_cached {
        cache::save(&path, &bytes).await;
    }
    Ok(scaled)
}

/// The image at this width, or its own if smaller. Unless `whole`, only its middle is kept, in the
/// shape of a cover.
fn scale(bytes: &[u8], width: u32, whole: bool) -> Option<Vec<u8>> {
    let image = image::load_from_memory(bytes).ok()?;
    let ratio = if whole {
        (image.width(), image.height())
    } else {
        RATIO
    };
    let widest = image.width().min(image.height() * ratio.0 / ratio.1);
    let width = width.min(MAX_WIDTH).min(widest).max(1);
    let height = (width * ratio.1).div_ceil(ratio.0);

    let mut cover = DynamicImage::new(width, height, image.color());
    // Lanczos by default
    let options = ResizeOptions::new().fit_into_destination(Some((0.5, 0.5)));
    Resizer::new().resize(&image, &mut cover, &options).ok()?;
    let mut png = Cursor::new(Vec::new());
    cover.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_are_scaled_but_never_enlarged() {
        let size = |width, height, wanted, whole| {
            let mut file = Cursor::new(Vec::new());
            DynamicImage::new_rgb8(width, height)
                .write_to(&mut file, ImageFormat::Png)
                .unwrap();
            let cover = scale(&file.into_inner(), wanted, whole).unwrap();
            let cover = image::load_from_memory(&cover).unwrap();
            (cover.width(), cover.height())
        };
        assert_eq!(size(250, 350, 40, false), (40, 56));
        assert_eq!(size(440, 248, 90, false), (90, 126));
        assert_eq!(size(50, 70, 90, false), (50, 70));
        assert_eq!(size(440, 248, 220, true), (220, 124));
        assert_eq!(size(440, 248, 900, true), (440, 248));
        assert!(scale(b"<html></html>", 40, false).is_none());
    }
}
