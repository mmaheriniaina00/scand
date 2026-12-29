//! One module per supported website: turn a pasted URL into a book, then a chapter into image URLs.
//!
//! Parsing functions take HTML/JSON text and never touch the network, so they can be tested alone.

use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::HashMap, time::Duration};
use url::Url;

const ANIME_SAMA: &str = "https://anime-sama.tv";
const SCAN_VF: &str = "https://www.scan-vf.net";
const LEL_SCAN: &str = "https://lelscan.net";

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

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("scand/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(20))
        .build()
        .expect("static HTTP client configuration is valid")
}

// ---------------------------------------------------------------- URL parsing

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
    let parts: Vec<&str> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    match host {
        "scan-vf.net" => {
            let slug = parts
                .first()
                .ok_or("Il manque le nom du manga dans l'URL.")?;
            Ok(Target {
                site: Site::ScanVf,
                book_url: format!("{SCAN_VF}/{slug}"),
                chapter: parts.get(1).and_then(|p| chapter_from_segment(p)),
            })
        }
        "lelscans.net" | "lelscan.net" => {
            let first = parts
                .first()
                .ok_or("Il manque le nom du manga dans l'URL.")?;
            let slug = ["lecture-en-ligne-", "lecture-ligne-", "scan-"]
                .iter()
                .find_map(|prefix| first.strip_prefix(prefix))
                .unwrap_or(first);
            let slug = slug.strip_suffix(".php").unwrap_or(slug);
            // Old links are /scan-slug/12/3, current ones are /slug/chapitre-12/3
            let chapter = parts.get(1).and_then(|p| {
                chapter_from_segment(p).or_else(|| is_chapter_id(p).then(|| p.to_string()))
            });
            Ok(Target {
                site: Site::LelScan,
                book_url: format!("{LEL_SCAN}/{slug}/"),
                chapter,
            })
        }
        h if h.starts_with("anime-sama.") => match parts.as_slice() {
            ["catalogue", slug, kind, lang, ..] if kind.starts_with("scan") => Ok(Target {
                site: Site::AnimeSama,
                book_url: format!("{ANIME_SAMA}/catalogue/{slug}/{kind}/{lang}/"),
                chapter: None,
            }),
            _ => Err(
                "Ouvre la page de lecture du scan sur anime-sama, puis copie son URL. \
                      Elle ressemble à anime-sama.tv/catalogue/berserk/scan/vf/."
                    .into(),
            ),
        },
        _ => Err(
            "Site non pris en charge. Utilise un lien anime-sama, scan-vf.net ou lelscan.net."
                .into(),
        ),
    }
}

/// Chapter ids end up in file names and URLs, so only harmless characters are accepted.
fn is_chapter_id(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_digit())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn chapter_from_segment(segment: &str) -> Option<String> {
    segment
        .strip_prefix("chapitre-")
        .filter(|id| is_chapter_id(id))
        .map(str::to_string)
}

fn chapter_number(id: &str) -> f64 {
    let end = id
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(id.len());
    id[..end].trim_end_matches('.').parse().unwrap_or(f64::MAX)
}

fn compare_chapters(a: &String, b: &String) -> Ordering {
    chapter_number(a)
        .total_cmp(&chapter_number(b))
        .then_with(|| a.cmp(b))
}

fn sort_chapters(mut chapters: Vec<String>) -> Vec<String> {
    chapters.sort_by(compare_chapters);
    chapters.dedup();
    chapters
}

// ---------------------------------------------------------------- Network

async fn get_text(client: &reqwest::Client, url: Url) -> Result<String> {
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

fn page(url: &str) -> Result<Url> {
    Url::parse(url).map_err(|_| format!("URL invalide : {url}"))
}

fn anime_sama_counts_url(site_title: &str) -> Url {
    let mut url = Url::parse(ANIME_SAMA).expect("constant URL");
    url.set_path("/s2/scans/get_nb_chap_et_img.php");
    url.query_pairs_mut().append_pair("oeuvre", site_title);
    url
}

pub async fn fetch_book(client: &reqwest::Client, target: &Target) -> Result<BookInfo> {
    let html = get_text(client, page(&target.book_url)?).await?;
    let info = match target.site {
        Site::ScanVf => parse_linked_book(&html, "h2.widget-title"),
        Site::LelScan => parse_linked_book(&html, "h1.hero-title"),
        Site::AnimeSama => {
            let site_title = first_text(&html, "#titreOeuvre").ok_or(LAYOUT_CHANGED)?;
            let counts = get_text(client, anime_sama_counts_url(&site_title)).await?;
            Ok(BookInfo {
                title: anime_sama_display_title(&site_title),
                chapters: sort_chapters(parse_anime_sama_counts(&counts)?.into_keys().collect()),
            })
        }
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
        Site::ScanVf => {
            let html = get_text(client, page(&format!("{book_url}/chapitre-{chapter}"))?).await?;
            parse_scan_vf_pages(&html)
        }
        Site::LelScan => {
            let html = get_text(client, page(&format!("{book_url}chapitre-{chapter}/"))?).await?;
            parse_lel_scan_pages(&html, chapter)?
        }
        Site::AnimeSama => {
            let html = get_text(client, page(book_url)?).await?;
            let site_title = first_text(&html, "#titreOeuvre").ok_or(LAYOUT_CHANGED)?;
            let counts = get_text(client, anime_sama_counts_url(&site_title)).await?;
            let count = parse_anime_sama_counts(&counts)?
                .remove(chapter)
                .unwrap_or(0);
            anime_sama_pages(&site_title, chapter, count)
        }
    };
    if pages.is_empty() {
        return Err(format!("Aucune image trouvée pour le chapitre {chapter}."));
    }
    Ok(pages)
}

// ---------------------------------------------------------------- Parsing

const LAYOUT_CHANGED: &str =
    "Page du site non reconnue. Le site a peut-être changé, scand doit être mis à jour.";

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("constant CSS selector")
}

fn first_text(html: &str, css: &str) -> Option<String> {
    let text: String = Html::parse_document(html)
        .select(&selector(css))
        .next()?
        .text()
        .collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// scan-vf and lelscan both list every chapter as links ending in `/chapitre-N` on the book page.
/// Pages also link to other books, so the slug is taken from the most linked one.
fn parse_linked_book(html: &str, title_css: &str) -> Result<BookInfo> {
    let title = first_text(html, title_css).ok_or(LAYOUT_CHANGED)?;
    let mut by_slug: HashMap<String, Vec<String>> = HashMap::new();
    for link in Html::parse_document(html).select(&selector("a[href*='/chapitre-']")) {
        let href = link.attr("href").unwrap_or_default().trim_end_matches('/');
        let mut segments = href.rsplit('/');
        let chapter = segments.next().and_then(chapter_from_segment);
        if let (Some(chapter), Some(slug)) = (chapter, segments.next()) {
            by_slug.entry(slug.to_string()).or_default().push(chapter);
        }
    }
    let chapters = by_slug
        .into_values()
        .map(sort_chapters)
        .max_by_key(Vec::len)
        .unwrap_or_default();
    Ok(BookInfo { title, chapters })
}

fn parse_scan_vf_pages(html: &str) -> Vec<Url> {
    let base = Url::parse(SCAN_VF).expect("constant URL");
    Html::parse_document(html)
        .select(&selector("#all img[data-src]"))
        .filter_map(|img| base.join(img.attr("data-src")?.trim()).ok())
        .collect()
}

#[derive(Deserialize)]
struct LelReaderData {
    chapter: String,
    pages: Vec<LelPage>,
}

#[derive(Deserialize)]
struct LelPage {
    src: String,
}

fn parse_lel_scan_pages(html: &str, chapter: &str) -> Result<Vec<Url>> {
    let json = Html::parse_document(html)
        .select(&selector("script#reader-data"))
        .next()
        .map(|script| script.text().collect::<String>())
        .ok_or(LAYOUT_CHANGED)?;
    let data: LelReaderData = serde_json::from_str(&json).map_err(|_| LAYOUT_CHANGED)?;
    // The site answers 200 with some other chapter when the requested one does not exist.
    if data.chapter != chapter {
        return Err(format!(
            "Le chapitre {chapter} n'existe pas sur lelscan.net."
        ));
    }
    let base = Url::parse(LEL_SCAN).expect("constant URL");
    Ok(data
        .pages
        .iter()
        .filter_map(|p| base.join(&p.src).ok())
        .collect())
}

fn parse_anime_sama_counts(json: &str) -> Result<HashMap<String, u32>> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|_| LAYOUT_CHANGED)?;
    let object = value.as_object().ok_or(LAYOUT_CHANGED)?;
    if object.contains_key("error") {
        return Err("anime-sama n'a pas encore d'images pour ce scan.".into());
    }
    Ok(object
        .iter()
        .filter(|(id, _)| is_chapter_id(id))
        .filter_map(|(id, n)| Some((id.clone(), u32::try_from(n.as_u64()?).ok()?)))
        .filter(|(_, n)| *n > 0)
        .collect())
}

fn anime_sama_pages(site_title: &str, chapter: &str, count: u32) -> Vec<Url> {
    (1..=count)
        .map(|n| {
            let mut url = Url::parse(ANIME_SAMA).expect("constant URL");
            url.path_segments_mut()
                .expect("https URL has a path")
                .extend(["s2", "scans", site_title, chapter, &format!("{n}.jpg")]);
            url
        })
        .collect()
}

fn anime_sama_display_title(site_title: &str) -> String {
    match site_title.strip_suffix(" Anglais") {
        Some(title) => format!("{title} (English)"),
        None => site_title.to_string(),
    }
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

    #[test]
    fn chapter_ids_cannot_escape_a_folder() {
        assert_eq!(chapter_from_segment("chapitre-.."), None);
        assert_eq!(chapter_from_segment("chapitre-1%2F.."), None);
        assert_eq!(chapter_from_segment("chapitre-12.5"), Some("12.5".into()));
    }

    #[test]
    fn book_page_lists_sorted_unique_chapters_of_the_main_book() {
        let html = r#"<h2 class="widget-title"> One&nbsp;Piece </h2>
            <a href="https://x/one_piece/chapitre-10">a</a><a href="https://x/one_piece/chapitre-2">b</a>
            <a href="https://x/one_piece/chapitre-2/">b</a><a href="https://x/one_piece/chapitre-2.5">c</a>
            <a href="https://x/naruto/chapitre-700">other</a>"#;
        let book = parse_linked_book(html, "h2.widget-title").unwrap();
        assert_eq!(book.title, "One Piece");
        assert_eq!(book.chapters, ["2", "2.5", "10"]);
    }

    #[test]
    fn scan_vf_pages_are_trimmed() {
        let html = r#"<img data-src="/logo.png"><div id="all"><img src="data:x" data-src=' https://www.scan-vf.net/uploads/01.webp '></div>"#;
        let pages = parse_scan_vf_pages(html);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].as_str(), "https://www.scan-vf.net/uploads/01.webp");
    }

    #[test]
    fn lel_scan_pages_and_missing_chapter() {
        let html = r#"<script type="application/json" id="reader-data">{"chapter":"5","pages":[{"n":1,"src":"/mangas/a/5/00.jpg"}]}</script>"#;
        let pages = parse_lel_scan_pages(html, "5").unwrap();
        assert_eq!(pages[0].as_str(), "https://lelscan.net/mangas/a/5/00.jpg");
        assert!(parse_lel_scan_pages(html, "6").is_err());
        assert!(parse_lel_scan_pages("<html></html>", "5").is_err());
    }

    #[test]
    fn anime_sama_counts_and_urls() {
        let counts = parse_anime_sama_counts(r#"{"1":2,"2":0,"../x":4}"#).unwrap();
        assert_eq!(counts, HashMap::from([("1".to_string(), 2)]));
        assert!(parse_anime_sama_counts(r#"{"error":"not found"}"#).is_err());
        let pages = anime_sama_pages("Fairy Tail", "1", 2);
        assert_eq!(
            pages[1].as_str(),
            "https://anime-sama.tv/s2/scans/Fairy%20Tail/1/2.jpg"
        );
        assert_eq!(
            anime_sama_display_title("One Piece Anglais"),
            "One Piece (English)"
        );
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
