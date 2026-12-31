//! Requests to the sites, with errors the user can read.

use super::Result;
use std::time::Duration;
use url::Url;

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("scand/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(20))
        .build()
        .expect("static HTTP client configuration is valid")
}

pub(super) async fn get_text(client: &reqwest::Client, url: Url) -> Result<String> {
    let host = url.host_str().unwrap_or_default().to_string();
    get(client, url)
        .await?
        .text()
        .await
        .map_err(|e| interrupted(&host, &e))
}

pub(super) async fn get_bytes(client: &reqwest::Client, url: Url) -> Result<Vec<u8>> {
    let host = url.host_str().unwrap_or_default().to_string();
    let bytes = get(client, url)
        .await?
        .bytes()
        .await
        .map_err(|e| interrupted(&host, &e))?;
    Ok(bytes.into())
}

fn interrupted(host: &str, error: &reqwest::Error) -> String {
    format!("Réponse de {host} interrompue ({}).", describe(error))
}

/// sushiscan.net only gives its images to those who say they come from its pages.
pub fn request(client: &reqwest::Client, url: Url) -> reqwest::RequestBuilder {
    let host = url.host_str().unwrap_or_default();
    let is_sushi_scan = host == "sushiscan.net" || host.ends_with(".sushiscan.net");
    let request = client.get(url);
    if is_sushi_scan {
        request.header(reqwest::header::REFERER, "https://sushiscan.net/")
    } else {
        request
    }
}

async fn get(client: &reqwest::Client, url: Url) -> Result<reqwest::Response> {
    let host = url.host_str().unwrap_or_default().to_string();
    let response = request(client, url)
        .send()
        .await
        .map_err(|e| format!("{host} ne répond pas ({}).", describe(&e)))?;
    if !response.status().is_success() {
        return Err(match response.status().as_u16() {
            404 => format!("Page introuvable sur {host}. Vérifie l'URL dans ton navigateur."),
            code => format!("{host} a refusé la demande (HTTP {code})."),
        });
    }
    Ok(response)
}

pub fn describe(error: &reqwest::Error) -> &'static str {
    if error.is_timeout() {
        "délai dépassé"
    } else if error.is_connect() {
        "connexion impossible"
    } else {
        "erreur réseau"
    }
}

pub(super) fn page(url: &str) -> Result<Url> {
    Url::parse(url).map_err(|_| format!("URL invalide : {url}"))
}
