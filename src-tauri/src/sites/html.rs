//! What the parsers of several sites share.

use scraper::{Html, Selector};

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

/// The text of every element found, such as the paragraphs of a summary.
pub(super) fn all_text(html: &str, css: &str) -> Option<String> {
    let html = Html::parse_document(html);
    let found = selector(css);
    let words: Vec<&str> = html
        .select(&found)
        .flat_map(|element| element.text())
        .flat_map(str::split_whitespace)
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_do_not_stick_together() {
        let html = "<div><p>Un&nbsp;pirate.</p><p> Un\n <br>trésor. </p></div>";
        assert_eq!(all_text(html, "div p").unwrap(), "Un pirate. Un trésor.");
        assert_eq!(all_text("<p> </p>", "p"), None);
        assert_eq!(all_text(html, "h1"), None);
    }
}
