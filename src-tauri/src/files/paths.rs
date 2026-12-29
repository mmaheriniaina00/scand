//! Names of files and folders. They are how existing downloads are recognised.

use std::path::{Path, PathBuf};

/// Titles come from web pages: keep them from escaping the output folder or breaking on
/// filesystems shared with Windows.
pub fn safe_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned: String = cleaned.trim_matches(['.', ' ']).chars().take(60).collect();
    let cleaned = cleaned.trim_end();
    if cleaned.is_empty() {
        "Sans titre".into()
    } else {
        cleaned.into()
    }
}

pub fn book_dir(output: &Path, title: &str) -> PathBuf {
    output.join(safe_name(title))
}

/// "One Piece c0012", or "One Piece c1000.5"
pub(super) fn chapter_name(title: &str, chapter: &str) -> String {
    let digits = chapter.chars().take_while(char::is_ascii_digit).count();
    let zeros = "0".repeat(4_usize.saturating_sub(digits));
    format!("{} c{zeros}{chapter}", safe_name(title))
}

pub fn chapter_dir(output: &Path, title: &str, chapter: &str) -> PathBuf {
    book_dir(output, title).join(chapter_name(title, chapter))
}

pub fn cbz_path(output: &Path, title: &str, chapter: &str) -> PathBuf {
    book_dir(output, title).join(format!("{}.cbz", chapter_name(title, chapter)))
}

/// The CBZ holding every chapter of a book.
pub fn bundle_path(output: &Path, title: &str) -> PathBuf {
    book_dir(output, title).join(format!("{}.cbz", safe_name(title)))
}

/// "One Piece c0012 p001.jpg". Flat rather than in folders: a space sorts before the `.`
/// of "c0012.5", a `/` does not.
pub(super) fn bundled_name(chapter_name: &str, image: &str) -> String {
    format!("{chapter_name} p{}", image.replace(['/', ' '], "_"))
}

/// `page` is the position in the chapter, starting at 1.
pub fn image_name(page: usize, extension: &str) -> String {
    format!("{page:03}.{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside_the_output_folder() {
        assert_eq!(safe_name("../../etc/passwd"), "etc passwd");
        assert_eq!(safe_name("Re:Zero ?"), "Re Zero");
        assert_eq!(safe_name(".."), "Sans titre");
        assert_eq!(safe_name("L'Attaque des Titans"), "L'Attaque des Titans");
        assert!(safe_name(&"進".repeat(200)).len() < 200);
    }

    #[test]
    fn chapters_sort_by_name() {
        let path = |chapter| cbz_path(Path::new("/out"), "A", chapter);
        assert_eq!(path("12"), Path::new("/out/A/A c0012.cbz"));
        assert_eq!(path("1000.5"), Path::new("/out/A/A c1000.5.cbz"));
        assert!(path("9") < path("10") && path("9.5") < path("10"));
    }
}
