//! scan-vf.net: images are the `data-src` attributes under `#all`.

use super::{
    BookInfo, Hit, Result, Site, Target,
    chapters::{chapter_from_segment, sort_chapters},
    html::{LAYOUT_CHANGED, first_text, paragraphs, selector, summary},
    http::{get_bytes, get_text, page},
};
use scraper::Html;
use serde::Deserialize;
use std::collections::HashMap;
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

pub(super) async fn fetch_summary(client: &reqwest::Client, slug: &str) -> Result<Option<String>> {
    let html = get_text(client, page(&format!("{BASE}/{slug}"))?).await?;
    Ok(summary(&paragraphs(&html, ".well h5 + p")))
}

pub(super) async fn fetch_book(client: &reqwest::Client, book_url: &str) -> Result<BookInfo> {
    let html = get_text(client, page(book_url)?).await?;
    parse_book(&html)
}

/// Every chapter is a link ending in `/chapitre-N`.
/// Pages also link to other books, so the slug is taken from the most linked one.
fn parse_book(html: &str) -> Result<BookInfo> {
    let title = first_text(html, "h2.widget-title").ok_or(LAYOUT_CHANGED)?;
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
    fn book_page_lists_sorted_unique_chapters_of_the_main_book() {
        let html = r#"<h2 class="widget-title"> One&nbsp;Piece </h2>
            <a href="https://x/one_piece/chapitre-10">a</a><a href="https://x/one_piece/chapitre-2">b</a>
            <a href="https://x/one_piece/chapitre-2/">b</a><a href="https://x/one_piece/chapitre-2.5">c</a>
            <a href="https://x/naruto/chapitre-700">other</a>"#;
        let book = parse_book(html).unwrap();
        assert_eq!(book.title, "One Piece");
        assert_eq!(book.chapters, ["2", "2.5", "10"]);
    }

    #[test]
    fn page_urls_are_trimmed() {
        let html = r#"<img data-src="/logo.png"><div id="all"><img src="data:x" data-src=' https://www.scan-vf.net/uploads/01.webp '></div>"#;
        let pages = parse_pages(html);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].as_str(), "https://www.scan-vf.net/uploads/01.webp");
    }
}
