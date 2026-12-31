//! One module per supported website: find a manga by its title or its URL, turn it into a book,
//! then a chapter into image URLs.
//!
//! Each one has `target`, `search`, `fetch_cover`, `fetch_book` and `fetch_pages`. Parsing functions take HTML/JSON text
//! and never touch the network, so they can be tested alone.

mod anime_sama;
mod chapters;
mod html;
mod http;
mod lel_scan;
mod scan_vf;
mod sushi_scan;

pub use http::{client as http_client, describe, request};

use serde::{Deserialize, Serialize};
use url::Url;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Site {
    AnimeSama,
    ScanVf,
    LelScan,
    SushiScan,
}

impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Self::AnimeSama => "anime-sama",
            Self::ScanVf => "scan-vf.net",
            Self::LelScan => "lelscan.net",
            Self::SushiScan => "sushiscan.net",
        }
    }
}

/// What the numbers of a book count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unit {
    Chapter,
    Volume,
}

impl Unit {
    pub fn of(book_url: &str) -> Self {
        // No other site has books by volumes
        if sushi_scan::is_volumes(book_url) {
            Self::Volume
        } else {
            Self::Chapter
        }
    }

    /// For messages. Both are masculine.
    pub fn name(self) -> &'static str {
        match self {
            Self::Chapter => "chapitre",
            Self::Volume => "volume",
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

/// A manga found by a search.
#[derive(Debug, Serialize)]
pub struct Hit {
    pub site: Site,
    /// What `fetch_versions` takes.
    pub url: String,
    pub title: String,
}

/// One of the scans a site has for the same manga, such as colour or black and white.
#[derive(Debug, Serialize)]
pub struct Version {
    pub name: String,
    /// What `parse_url` takes.
    pub url: String,
}

#[derive(Debug)]
pub struct BookInfo {
    pub title: String,
    pub chapters: Vec<String>,
}

pub fn parse_url(input: &str) -> Result<Target> {
    let (site, path) = split_url(input)?;
    let path: Vec<&str> = path.iter().map(String::as_str).collect();
    match site {
        Site::AnimeSama => anime_sama::target(&path),
        Site::ScanVf => scan_vf::target(&path),
        Site::LelScan => lel_scan::target(&path),
        Site::SushiScan => sushi_scan::target(&path),
    }
}

/// The site a URL belongs to, and the segments of its path.
fn split_url(input: &str) -> Result<(Site, Vec<String>)> {
    let input = input.trim();
    let with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let url = Url::parse(&with_scheme).map_err(|_| "Cette adresse n'est pas une URL valide.")?;
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    let site =
        match host {
            "scan-vf.net" => Site::ScanVf,
            "lelscans.net" | "lelscan.net" => Site::LelScan,
            "sushiscan.net" => Site::SushiScan,
            h if h.starts_with("anime-sama.") => Site::AnimeSama,
            _ => return Err(
                "Site non pris en charge. Utilise un lien anime-sama, scan-vf.net, lelscan.net ou sushiscan.net."
                    .into(),
            ),
        };
    let path = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).map(String::from).collect())
        .unwrap_or_default();
    Ok((site, path))
}

pub async fn search(client: &reqwest::Client, site: Site, query: &str) -> Result<Vec<Hit>> {
    match site {
        Site::AnimeSama => anime_sama::search(client, query).await,
        Site::ScanVf => scan_vf::search(client, query).await,
        Site::LelScan => lel_scan::search(client, query).await,
        Site::SushiScan => sushi_scan::search(client, query).await,
    }
}

/// The books behind the URL of a search result or a pasted one. Never empty.
pub async fn fetch_versions(client: &reqwest::Client, input: &str) -> Result<Vec<Version>> {
    let (site, path) = split_url(input)?;
    let path: Vec<&str> = path.iter().map(String::as_str).collect();
    if let (Site::AnimeSama, Some(slug)) = (site, anime_sama::manga_slug(&path)) {
        return anime_sama::fetch_versions(client, slug).await;
    }
    if site == Site::SushiScan
        && let Some(versions) = sushi_scan::fetch_versions(client, &path).await?
    {
        return Ok(versions);
    }
    parse_url(input)?;
    Ok(vec![Version {
        name: site.name().into(),
        url: input.into(),
    }])
}

/// What identifies a cover: the same for a search result and the book it leads to.
#[derive(Debug, PartialEq)]
pub struct Cover {
    pub site: Site,
    pub slug: String,
}

impl Cover {
    pub fn of(url: &str) -> Result<Self> {
        let (site, path) = split_url(url)?;
        let slug = match site {
            Site::AnimeSama | Site::SushiScan => path.get(1),
            Site::ScanVf | Site::LelScan => path.first(),
        };
        Ok(Self {
            site,
            slug: slug.ok_or("Il manque le nom du manga dans l'URL.")?.clone(),
        })
    }

    pub async fn fetch(&self, client: &reqwest::Client) -> Result<Vec<u8>> {
        match self.site {
            Site::AnimeSama => anime_sama::fetch_cover(client, &self.slug).await,
            Site::ScanVf => scan_vf::fetch_cover(client, &self.slug).await,
            Site::LelScan => lel_scan::fetch_cover(client, &self.slug).await,
            Site::SushiScan => sushi_scan::fetch_cover(client, &self.slug).await,
        }
    }
}

pub async fn fetch_book(client: &reqwest::Client, target: &Target) -> Result<BookInfo> {
    let book_url = &target.book_url;
    let info = match target.site {
        Site::AnimeSama => anime_sama::fetch_book(client, book_url).await,
        Site::ScanVf => scan_vf::fetch_book(client, book_url).await,
        Site::LelScan => lel_scan::fetch_book(client, book_url).await,
        Site::SushiScan => sushi_scan::fetch_book(client, book_url).await,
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
        Site::SushiScan => sushi_scan::fetch_pages(client, book_url, chapter).await,
    }?;
    if pages.is_empty() {
        let unit = Unit::of(book_url).name();
        return Err(format!("Aucune image trouvée pour le {unit} {chapter}."));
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
        let sushi = "https://sushiscan.net/catalogue/one-piece/";
        for (url, book, chapter) in [
            (sushi.to_string(), sushi.to_string(), None),
            (format!("{sushi}chapitre-3"), sushi.into(), Some("3".into())),
            (format!("{sushi}volumes/"), format!("{sushi}volumes/"), None),
        ] {
            assert_eq!(target(&url), (Site::SushiScan, book, chapter));
        }
    }

    #[test]
    fn rejects_unusable_urls() {
        for url in [
            "",
            "pas une url",
            "https://example.com/one-piece",
            "https://scan-vf.net/",
            "https://sushiscan.net/catalogue/",
            "https://anime-sama.tv/catalogue/berserk/",
            "https://anime-sama.tv/catalogue/berserk/saison1/vf/",
        ] {
            assert!(parse_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn a_search_result_and_its_book_share_a_cover() {
        let cover = |url: &str| Cover::of(url).unwrap();
        let berserk = cover("https://anime-sama.tv/catalogue/berserk/");
        assert_eq!(berserk.slug, "berserk");
        assert_eq!(
            berserk,
            cover("https://anime-sama.tv/catalogue/berserk/scan/vf/")
        );
        assert_eq!(cover("https://www.scan-vf.net/one_piece").slug, "one_piece");
        assert_eq!(cover("https://lelscan.net/one-piece/").slug, "one-piece");
        let sushi = "https://sushiscan.net/catalogue/berserk/";
        assert_eq!(cover(sushi), cover(&format!("{sushi}volumes/")));
        assert_eq!(Unit::of(sushi), Unit::Chapter);
        assert_eq!(Unit::of(&format!("{sushi}volumes/")), Unit::Volume);
        // A manga whose slug would be "volumes"
        let volumes = "https://sushiscan.net/catalogue/volumes/";
        assert_eq!(Unit::of(volumes), Unit::Chapter);
        assert!(Cover::of("https://example.com/one-piece").is_err());
    }

    /// Talks to the real sites: `cargo test -- --ignored`
    async fn check_live_search(site: Site, query: &str, title: &str) {
        let client = http_client();
        let hits = search(&client, site, query).await.unwrap();
        let hit = hits.iter().find(|hit| hit.title == title).expect("found");
        for version in fetch_versions(&client, &hit.url).await.unwrap() {
            println!("{}: {} {}", hit.title, version.name, version.url);
            let target = parse_url(&version.url).unwrap();
            assert!(
                !fetch_book(&client, &target)
                    .await
                    .unwrap()
                    .chapters
                    .is_empty()
            );
        }
        let cover = Cover::of(&hit.url).unwrap().fetch(&client).await.unwrap();
        assert!(image::guess_format(&cover).is_ok());
        assert!(search(&client, site, "zzzzqq").await.unwrap().is_empty());
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_search_anime_sama() {
        check_live_search(Site::AnimeSama, "one piece", "One Piece").await;
        // Its cover is not named after its slug
        check_live_search(Site::AnimeSama, "dragon ball", "Dragon Ball Super").await;
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_search_scan_vf() {
        check_live_search(Site::ScanVf, "one", "One Piece").await;
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_search_lel_scan() {
        check_live_search(Site::LelScan, "piece", "One Piece").await;
        check_live_search(Site::LelScan, "dr. stone", "Dr Stone").await;
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_search_sushi_scan() {
        check_live_search(Site::SushiScan, "one piece", "One Piece").await;
        // Without a search before it
        let cover = Cover::of("https://sushiscan.net/catalogue/berserk/").unwrap();
        let cover = cover.fetch(&http_client()).await.unwrap();
        assert!(image::guess_format(&cover).is_ok());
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
        let image = request(&client, pages[0].clone()).send().await.unwrap();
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

    #[tokio::test]
    #[ignore = "network"]
    async fn live_sushi_scan() {
        // Neither URL can be guessed from that of the manga
        let manga = "https://sushiscan.net/catalogue/1-blue-lock/";
        check_live(manga, "340.2").await;
        check_live(&format!("{manga}volumes/"), "1").await;

        let link = "https://sushiscan.net/blue-lock-vol-1/";
        let versions = fetch_versions(&http_client(), link).await.unwrap();
        let target = parse_url(&versions[0].url).unwrap();
        assert_eq!(target.book_url, format!("{manga}volumes/"));
        assert_eq!(target.chapter.as_deref(), Some("1"));
    }
}
