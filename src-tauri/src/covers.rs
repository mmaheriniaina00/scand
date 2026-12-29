//! Covers, served to the UI as `cover://localhost/<book URL>?width=<pixels>`.
//!
//! The cache folder keeps them as the sites give them. They are scaled here to the size they are
//! shown at, because WebKit skips pixels when it shrinks an image a lot.

use crate::{
    sites::{Cover, Result},
    state::App,
};
use fast_image_resize::{ResizeOptions, Resizer};
use image::{DynamicImage, ImageFormat};
use percent_encoding::percent_decode_str;
use std::{io::Cursor, path::Path};
use tauri::{
    AppHandle, Manager,
    http::{Request, Response, StatusCode, header::CONTENT_TYPE},
};
use tokio::fs;

pub const SCHEME: &str = "cover";

/// Width and height of a cover, as in `src/styles/_cover.scss`.
const RATIO: (u32, u32) = (5, 7);
const MAX_WIDTH: u32 = 1000;

pub async fn serve(handle: AppHandle, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let url = percent_decode_str(request.uri().path().trim_start_matches('/')).decode_utf8_lossy();
    let width = request
        .uri()
        .query()
        .and_then(|query| query.strip_prefix("width=")?.parse().ok())
        .unwrap_or(MAX_WIDTH);
    // Without a cover, the UI shows the initial of the title
    let (status, kind, body) = match load(&handle, &url, width).await {
        Ok(cover) => (StatusCode::OK, "image/png", cover),
        Err(error) => (StatusCode::NOT_FOUND, "text/plain", error.into_bytes()),
    };
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, kind)
        .body(body)
        .expect("constant headers")
}

/// The cover as a PNG.
async fn load(handle: &AppHandle, book_url: &str, width: u32) -> Result<Vec<u8>> {
    let cover = Cover::of(book_url)?;
    let dir = handle
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("covers");
    // A slug is one segment of a URL, so it holds no slash
    let path = dir.join(format!("{} {}", cover.site.name(), cover.slug));

    let cached = fs::read(&path).await.ok();
    let is_cached = cached.is_some();
    let bytes = match cached {
        Some(bytes) => bytes,
        None => cover.fetch(&handle.state::<App>().client).await?,
    };
    let scaled = scale(&bytes, width).ok_or("Image illisible.")?;
    if !is_cached && let Err(error) = save(&path, &bytes).await {
        eprintln!("{}: {error}", path.display());
    }
    Ok(scaled)
}

/// Cuts the middle of the image to the shape of a cover, at this width or its own if smaller.
fn scale(bytes: &[u8], width: u32) -> Option<Vec<u8>> {
    let image = image::load_from_memory(bytes).ok()?;
    let widest = image.width().min(image.height() * RATIO.0 / RATIO.1);
    let width = width.min(MAX_WIDTH).min(widest).max(1);
    let height = (width * RATIO.1).div_ceil(RATIO.0);

    let mut cover = DynamicImage::new(width, height, image.color());
    // Lanczos by default
    let options = ResizeOptions::new().fit_into_destination(Some((0.5, 0.5)));
    Resizer::new().resize(&image, &mut cover, &options).ok()?;
    let mut png = Cursor::new(Vec::new());
    cover.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

async fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).await?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    fs::write(&partial, bytes).await?;
    fs::rename(partial, path).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_are_cut_and_scaled_but_never_enlarged() {
        let size = |width, height, wanted| {
            let mut file = Cursor::new(Vec::new());
            DynamicImage::new_rgb8(width, height)
                .write_to(&mut file, ImageFormat::Png)
                .unwrap();
            let cover = scale(&file.into_inner(), wanted).unwrap();
            let cover = image::load_from_memory(&cover).unwrap();
            (cover.width(), cover.height())
        };
        assert_eq!(size(250, 350, 40), (40, 56));
        assert_eq!(size(440, 248, 90), (90, 126));
        assert_eq!(size(50, 70, 90), (50, 70));
        assert!(scale(b"<html></html>", 40).is_none());
    }
}
