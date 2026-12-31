//! lelscan.net, formerly lelscans.net: pages come from the `#reader-data` JSON.

use super::{
    BookInfo, Hit, Result, Site, Target,
    chapters::{chapter_from_segment, is_chapter_id},
    html::{LAYOUT_CHANGED, parse_linked_book, selector},
    http::{get_bytes, get_text, page},
};
use scraper::Html;
use serde::Deserialize;
use url::Url;

const BASE: &str = "https://lelscan.net";

pub(super) fn target(path: &[&str]) -> Result<Target> {
    let first = path
        .first()
        .ok_or("Il manque le nom du manga dans l'URL.")?;
    let slug = ["lecture-en-ligne-", "lecture-ligne-", "scan-"]
        .iter()
        .find_map(|prefix| first.strip_prefix(prefix))
        .unwrap_or(first);
    let slug = slug.strip_suffix(".php").unwrap_or(slug);
    // Old links are /scan-slug/12/3, current ones are /slug/chapitre-12/3
    let chapter = path
        .get(1)
        .and_then(|p| chapter_from_segment(p).or_else(|| is_chapter_id(p).then(|| p.to_string())));
    Ok(Target {
        site: Site::LelScan,
        book_url: format!("{BASE}/{slug}/"),
        chapter,
    })
}

/// The home page lists every manga: the site has no search of its own.
pub(super) async fn search(client: &reqwest::Client, query: &str) -> Result<Vec<Hit>> {
    let html = get_text(client, page(BASE)?).await?;
    let mut hits = parse_catalogue(&html)?;
    hits.retain(|hit| matches(&hit.title, query));
    Ok(hits)
}

/// Whether a title has every word of the query. The site writes titles without punctuation:
/// "Dr Stone", "D Gray Man".
fn matches(title: &str, query: &str) -> bool {
    let title = title.to_lowercase();
    let query = query.to_lowercase();
    let mut words = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .peekable();
    words.peek().is_some() && words.all(|word| title.contains(word))
}

fn parse_catalogue(html: &str) -> Result<Vec<Hit>> {
    let name = selector(".cat-name");
    let hits: Vec<Hit> = Html::parse_document(html)
        .select(&selector(".cat-item[data-slug]"))
        .filter_map(|item| {
            let title: String = item.select(&name).next()?.text().collect();
            Some(Hit {
                site: Site::LelScan,
                url: format!("{BASE}/{}/", item.attr("data-slug")?),
                title: title.trim().to_string(),
            })
        })
        .collect();
    if hits.is_empty() {
        return Err(LAYOUT_CHANGED.into());
    }
    Ok(hits)
}

pub(super) async fn fetch_cover(client: &reqwest::Client, slug: &str) -> Result<Vec<u8>> {
    let url = format!("{BASE}/mangas/{slug}/thumb_cover.jpg");
    get_bytes(client, page(&url)?).await
}

pub(super) async fn fetch_book(client: &reqwest::Client, book_url: &str) -> Result<BookInfo> {
    let html = get_text(client, page(book_url)?).await?;
    parse_linked_book(&html, "h1.hero-title")
}

pub(super) async fn fetch_pages(
    client: &reqwest::Client,
    book_url: &str,
    chapter: &str,
) -> Result<Vec<Url>> {
    let html = get_text(client, page(&format!("{book_url}chapitre-{chapter}/"))?).await?;
    parse_pages(&html, chapter)
}

#[derive(Deserialize)]
struct ReaderData {
    chapter: String,
    pages: Vec<Page>,
}

#[derive(Deserialize)]
struct Page {
    src: String,
}

fn parse_pages(html: &str, chapter: &str) -> Result<Vec<Url>> {
    let json = Html::parse_document(html)
        .select(&selector("script#reader-data"))
        .next()
        .map(|script| script.text().collect::<String>())
        .ok_or(LAYOUT_CHANGED)?;
    let data: ReaderData = serde_json::from_str(&json).map_err(|_| LAYOUT_CHANGED)?;
    // The site answers 200 with some other chapter when the requested one does not exist.
    if data.chapter != chapter {
        return Err(format!(
            "Le chapitre {chapter} n'existe pas sur lelscan.net."
        ));
    }
    let base = Url::parse(BASE).expect("constant URL");
    Ok(data
        .pages
        .iter()
        .filter_map(|p| base.join(&p.src).ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue() {
        let html = r#"<li class="cat-item" data-slug="one-piece"><span class="cat-name"> One Piece </span></li>"#;
        let hits = parse_catalogue(html).unwrap();
        assert_eq!(hits[0].title, "One Piece");
        assert_eq!(hits[0].url, "https://lelscan.net/one-piece/");
        assert!(parse_catalogue("<html></html>").is_err());
    }

    #[test]
    fn punctuation_does_not_matter() {
        assert!(matches("Dr Stone", "dr. stone"));
        assert!(matches("D Gray Man", "D.Gray-man"));
        assert!(matches("One Piece", "pie"));
        assert!(!matches("One Piece", "one punch"));
        assert!(!matches("One Piece", "..."));
    }

    #[test]
    fn pages_and_missing_chapter() {
        let html = r#"<script type="application/json" id="reader-data">{"chapter":"5","pages":[{"n":1,"src":"/mangas/a/5/00.jpg"}]}</script>"#;
        let pages = parse_pages(html, "5").unwrap();
        assert_eq!(pages[0].as_str(), "https://lelscan.net/mangas/a/5/00.jpg");
        assert!(parse_pages(html, "6").is_err());
        assert!(parse_pages("<html></html>", "5").is_err());
    }
}
