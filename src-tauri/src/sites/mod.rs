//! One module per supported website: turn a pasted URL into a book, then a chapter into image URLs.
//!
//! Each one has `target`, `fetch_book` and `fetch_pages`. Parsing functions take HTML/JSON text
//! and never touch the network, so they can be tested alone.

mod anime_sama;
mod chapters;
mod html;
mod http;
mod lel_scan;
mod scan_vf;

pub use http::{client as http_client, describe};

use serde::{Deserialize, Serialize};
use url::Url;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Site {
    AnimeSama,
    ScanVf,
    LelScan,
}

impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Self::AnimeSama => "anime-sama",
            Self::ScanVf => "scan-vf.net",
            Self::LelScan => "lelscan.net",
        }
    }
}

/// What a pasted URL points to, before any request is made.
#[derive(Debug, PartialEq)]
pub struct Target {
    pub site: Site,
    /// Canonical page of the book, also used as its identity in the library.
    pub book_url: String,
    pub chapter: Option<String>,
}

#[derive(Debug)]
pub struct BookInfo {
    pub title: String,
    pub chapters: Vec<String>,
}

pub fn parse_url(input: &str) -> Result<Target> {
    let input = input.trim();
    let with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let url = Url::parse(&with_scheme).map_err(|_| "Cette adresse n'est pas une URL valide.")?;
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    let path: Vec<&str> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    match host {
        "scan-vf.net" => scan_vf::target(&path),
        "lelscans.net" | "lelscan.net" => lel_scan::target(&path),
        h if h.starts_with("anime-sama.") => anime_sama::target(&path),
        _ => Err(
            "Site non pris en charge. Utilise un lien anime-sama, scan-vf.net ou lelscan.net."
                .into(),
        ),
    }
}

pub async fn fetch_book(client: &reqwest::Client, target: &Target) -> Result<BookInfo> {
    let book_url = &target.book_url;
    let info = match target.site {
        Site::AnimeSama => anime_sama::fetch_book(client, book_url).await,
        Site::ScanVf => scan_vf::fetch_book(client, book_url).await,
        Site::LelScan => lel_scan::fetch_book(client, book_url).await,
    }?;
    if info.chapters.is_empty() {
        return Err("Aucun chapitre trouvé sur cette page.".into());
    }
    Ok(info)
}

pub async fn fetch_pages(
    client: &reqwest::Client,
    site: Site,
    book_url: &str,
    chapter: &str,
) -> Result<Vec<Url>> {
    let pages = match site {
        Site::AnimeSama => anime_sama::fetch_pages(client, book_url, chapter).await,
        Site::ScanVf => scan_vf::fetch_pages(client, book_url, chapter).await,
        Site::LelScan => lel_scan::fetch_pages(client, book_url, chapter).await,
    }?;
    if pages.is_empty() {
        return Err(format!("Aucune image trouvée pour le chapitre {chapter}."));
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(url: &str) -> (Site, String, Option<String>) {
        let t = parse_url(url).unwrap();
        (t.site, t.book_url, t.chapter)
    }

    #[test]
    fn parses_every_documented_url_form() {
        let vf = "https://www.scan-vf.net/one_piece".to_string();
        assert_eq!(
            target("https://www.scan-vf.net/one_piece"),
            (Site::ScanVf, vf.clone(), None)
        );
        assert_eq!(
            target("scan-vf.net/one_piece/chapitre-139.5/1"),
            (Site::ScanVf, vf, Some("139.5".into()))
        );
        let lel = "https://lelscan.net/one-piece/".to_string();
        for (url, chapter) in [
            ("https://lelscans.net/scan-one-piece/1142", Some("1142")),
            ("https://lelscans.net/scan-one-piece/1142/5", Some("1142")),
            ("https://lelscans.net/lecture-ligne-one-piece", None),
            ("https://lelscans.net/lecture-en-ligne-one-piece.php", None),
            ("https://lelscan.net/one-piece/chapitre-1142/", Some("1142")),
        ] {
            assert_eq!(
                target(url),
                (Site::LelScan, lel.clone(), chapter.map(String::from))
            );
        }
        assert_eq!(
            target("https://anime-sama.to/catalogue/one-piece/scan_noir-et-blanc/va/"),
            (
                Site::AnimeSama,
                "https://anime-sama.tv/catalogue/one-piece/scan_noir-et-blanc/va/".into(),
                None
            )
        );
    }

    #[test]
    fn rejects_unusable_urls() {
        for url in [
            "",
            "pas une url",
            "https://example.com/one-piece",
            "https://scan-vf.net/",
            "https://anime-sama.tv/catalogue/berserk/",
            "https://anime-sama.tv/catalogue/berserk/saison1/vf/",
        ] {
            assert!(parse_url(url).is_err(), "{url}");
        }
    }

    /// Talks to the real sites: `cargo test -- --ignored`
    async fn check_live(url: &str, chapter: &str) {
        let client = http_client();
        let target = parse_url(url).unwrap();
        let book = fetch_book(&client, &target).await.unwrap();
        assert!(
            book.chapters.iter().any(|c| c == chapter),
            "{:?}",
            book.title
        );
        let pages = fetch_pages(&client, target.site, &target.book_url, chapter)
            .await
            .unwrap();
        println!(
            "{}: {} chapters, {} pages",
            book.title,
            book.chapters.len(),
            pages.len()
        );
        assert!(pages.len() > 5);
        let image = client.get(pages[0].clone()).send().await.unwrap();
        let kind = image.headers()["content-type"].to_str().unwrap();
        assert!(kind.starts_with("image/"), "{kind}");
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_anime_sama() {
        check_live("https://anime-sama.to/catalogue/berserk/scan/vf/", "2").await;
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_scan_vf() {
        check_live("https://www.scan-vf.net/one_piece", "1").await;
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_lel_scan() {
        check_live("https://lelscans.net/scan-one-piece/1142", "1142").await;
    }
}
