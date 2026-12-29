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
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{host} ne répond pas ({}).", describe(&e)))?;
    if !response.status().is_success() {
        return Err(match response.status().as_u16() {
            404 => format!("Page introuvable sur {host}. Vérifie l'URL dans ton navigateur."),
            code => format!("{host} a refusé la demande (HTTP {code})."),
        });
    }
    response
        .text()
        .await
        .map_err(|e| format!("Réponse de {host} interrompue ({}).", describe(&e)))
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
