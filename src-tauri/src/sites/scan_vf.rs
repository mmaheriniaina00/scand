//! scan-vf.net: images are the `data-src` attributes under `#all`.

use super::{
    BookInfo, Hit, Result, Site, Target,
    chapters::chapter_from_segment,
    html::{LAYOUT_CHANGED, parse_linked_book, selector},
    http::{get_bytes, get_text, page},
};
use scraper::Html;
use serde::Deserialize;
use url::Url;

const BASE: &str = "https://www.scan-vf.net";

pub(super) fn target(path: &[&str]) -> Result<Target> {
    let slug = path
        .first()
        .ok_or("Il manque le nom du manga dans l'URL.")?;
    Ok(Target {
        site: Site::ScanVf,
        book_url: format!("{BASE}/{slug}"),
        chapter: path.get(1).and_then(|p| chapter_from_segment(p)),
    })
}

pub(super) async fn search(client: &reqwest::Client, query: &str) -> Result<Vec<Hit>> {
    let mut url = page(&format!("{BASE}/search"))?;
    url.query_pairs_mut().append_pair("query", query);
    parse_search(&get_text(client, url).await?)
}

#[derive(Deserialize)]
struct Suggestions {
    suggestions: Vec<Suggestion>,
}

#[derive(Deserialize)]
struct Suggestion {
    value: String,
    /// Slug of the manga
    data: String,
}

fn parse_search(json: &str) -> Result<Vec<Hit>> {
    let found: Suggestions = serde_json::from_str(json).map_err(|_| LAYOUT_CHANGED)?;
    Ok(found
        .suggestions
        .into_iter()
        .map(|s| Hit {
            site: Site::ScanVf,
            url: format!("{BASE}/{}", s.data),
            title: s.value,
        })
        .collect())
}

pub(super) async fn fetch_cover(client: &reqwest::Client, slug: &str) -> Result<Vec<u8>> {
    let url = format!("{BASE}/uploads/manga/{slug}/cover/cover_250x350.jpg");
    get_bytes(client, page(&url)?).await
}

pub(super) async fn fetch_book(client: &reqwest::Client, book_url: &str) -> Result<BookInfo> {
    let html = get_text(client, page(book_url)?).await?;
    parse_linked_book(&html, "h2.widget-title")
}

pub(super) async fn fetch_pages(
    client: &reqwest::Client,
    book_url: &str,
    chapter: &str,
) -> Result<Vec<Url>> {
    let html = get_text(client, page(&format!("{book_url}/chapitre-{chapter}"))?).await?;
    Ok(parse_pages(&html))
}

fn parse_pages(html: &str) -> Vec<Url> {
    let base = Url::parse(BASE).expect("constant URL");
    Html::parse_document(html)
        .select(&selector("#all img[data-src]"))
        .filter_map(|img| base.join(img.attr("data-src")?.trim()).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_results() {
        let hits =
            parse_search(r#"{"suggestions":[{"value":"One Piece","data":"one_piece"}]}"#).unwrap();
        assert_eq!(hits[0].title, "One Piece");
        assert_eq!(hits[0].url, "https://www.scan-vf.net/one_piece");
        assert!(parse_search(r#"{"suggestions":[]}"#).unwrap().is_empty());
        assert!(parse_search("<html></html>").is_err());
    }

    #[test]
    fn page_urls_are_trimmed() {
        let html = r#"<img data-src="/logo.png"><div id="all"><img src="data:x" data-src=' https://www.scan-vf.net/uploads/01.webp '></div>"#;
        let pages = parse_pages(html);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].as_str(), "https://www.scan-vf.net/uploads/01.webp");
    }
}
