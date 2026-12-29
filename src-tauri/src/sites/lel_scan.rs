//! lelscan.net, formerly lelscans.net: pages come from the `#reader-data` JSON.

use super::{
    BookInfo, Result, Site, Target,
    chapters::{chapter_from_segment, is_chapter_id},
    html::{LAYOUT_CHANGED, parse_linked_book, selector},
    http::{get_text, page},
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
    fn pages_and_missing_chapter() {
        let html = r#"<script type="application/json" id="reader-data">{"chapter":"5","pages":[{"n":1,"src":"/mangas/a/5/00.jpg"}]}</script>"#;
        let pages = parse_pages(html, "5").unwrap();
        assert_eq!(pages[0].as_str(), "https://lelscan.net/mangas/a/5/00.jpg");
        assert!(parse_pages(html, "6").is_err());
        assert!(parse_pages("<html></html>", "5").is_err());
    }
}
