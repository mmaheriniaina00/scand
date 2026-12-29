//! Chapter ids: strings such as "12" or "1000.5", sorted by number.

use std::cmp::Ordering;

/// Chapter ids end up in file names and URLs, so only harmless characters are accepted.
pub(super) fn is_chapter_id(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_digit())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

pub(super) fn chapter_from_segment(segment: &str) -> Option<String> {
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

pub(super) fn sort_chapters(mut chapters: Vec<String>) -> Vec<String> {
    chapters.sort_by(compare_chapters);
    chapters.dedup();
    chapters
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_ids_cannot_escape_a_folder() {
        assert_eq!(chapter_from_segment("chapitre-.."), None);
        assert_eq!(chapter_from_segment("chapitre-1%2F.."), None);
        assert_eq!(chapter_from_segment("chapitre-12.5"), Some("12.5".into()));
    }
}
