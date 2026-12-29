//! What the parsers of several sites share.

use super::{
    BookInfo, Result,
    chapters::{chapter_from_segment, sort_chapters},
};
use scraper::{Html, Selector};
use std::collections::HashMap;

/// Shown when a page does not hold what a parser looks for.
pub(super) const LAYOUT_CHANGED: &str =
    "Page du site non reconnue. Le site a peut-être changé, scand doit être mis à jour.";

pub(super) fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("constant CSS selector")
}

pub(super) fn first_text(html: &str, css: &str) -> Option<String> {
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
pub(super) fn parse_linked_book(html: &str, title_css: &str) -> Result<BookInfo> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
