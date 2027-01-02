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

/// The paragraphs of a summary: every element found, itself cut where it has a blank line.
pub(super) fn paragraphs(html: &str, css: &str) -> Vec<String> {
    let mut found = Vec::new();
    for element in Html::parse_document(html).select(&selector(css)) {
        let text: String = element.text().collect();
        let mut words: Vec<&str> = Vec::new();
        // The empty line ends the last paragraph
        for line in text.lines().chain([""]) {
            if !line.trim().is_empty() {
                words.extend(line.split_whitespace());
            } else if !words.is_empty() {
                found.push(words.join(" "));
                words.clear();
            }
        }
    }
    found
}

/// A summary as the UI takes it: one paragraph per line.
pub(super) fn summary(paragraphs: &[String]) -> Option<String> {
    (!paragraphs.is_empty()).then(|| paragraphs.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_of_a_summary() {
        let html =
            "<div><p>Un&nbsp;pirate.</p><p> Un\n <br>trésor.\r\n \r\n Une île. </p><p> </p></div>";
        let found = paragraphs(html, "div p");
        assert_eq!(found, ["Un pirate.", "Un trésor.", "Une île."]);
        assert_eq!(summary(&found).unwrap(), "Un pirate.\nUn trésor.\nUne île.");
        assert_eq!(summary(&paragraphs(html, "h1")), None);
    }
}
