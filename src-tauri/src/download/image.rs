//! One image: fetch it, with a few retries, and write it.

use crate::sites;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::fs;
use url::Url;

const ATTEMPTS: u32 = 3;

pub(super) fn extension(url: &Url) -> &str {
    Path::new(url.path())
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.len() <= 4 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("jpg")
}

pub(super) async fn save_image(
    client: &reqwest::Client,
    url: &Url,
    path: &PathBuf,
) -> Result<(), String> {
    if fs::metadata(path).await.is_ok_and(|m| m.len() > 0) {
        return Ok(());
    }
    let mut attempt = 1;
    let bytes = loop {
        match fetch_image(client, url).await {
            Ok(bytes) => break bytes,
            Err((message, retry)) if !retry || attempt == ATTEMPTS => return Err(message),
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(500 * u64::from(attempt))).await;
                attempt += 1;
            }
        }
    };
    let partial = path.with_added_extension("part");
    let written = async {
        fs::write(&partial, &bytes).await?;
        fs::rename(&partial, path).await
    };
    written
        .await
        .map_err(|e| format!("écriture impossible ({e})"))
}

/// The error says whether trying again may help.
async fn fetch_image(client: &reqwest::Client, url: &Url) -> Result<Vec<u8>, (String, bool)> {
    let network = |e: reqwest::Error| (sites::describe(&e).to_string(), true);
    let response = sites::request(client, url.clone())
        .send()
        .await
        .map_err(network)?;
    let status = response.status();
    if !status.is_success() {
        let retry = status.is_server_error() || status.as_u16() == 429;
        return Err((format!("HTTP {}", status.as_u16()), retry));
    }
    let is_html = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/"));
    let bytes = response.bytes().await.map_err(network)?;
    if is_html || bytes.is_empty() {
        return Err(("le site n'a pas renvoyé d'image".into(), false));
    }
    Ok(bytes.to_vec())
}
