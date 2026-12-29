//! scan-vf.net: images are the `data-src` attributes under `#all`.

use super::{
    BookInfo, Result, Site, Target,
    chapters::chapter_from_segment,
    html::{parse_linked_book, selector},
    http::{get_text, page},
};
use scraper::Html;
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
    fn page_urls_are_trimmed() {
        let html = r#"<img data-src="/logo.png"><div id="all"><img src="data:x" data-src=' https://www.scan-vf.net/uploads/01.webp '></div>"#;
        let pages = parse_pages(html);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].as_str(), "https://www.scan-vf.net/uploads/01.webp");
    }
}
