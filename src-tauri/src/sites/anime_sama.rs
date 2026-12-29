//! anime-sama: page counts come from a JSON endpoint keyed by the exact `#titreOeuvre`
//! title, and image URLs are built from them.

use super::{
    BookInfo, Result, Site, Target,
    chapters::{is_chapter_id, sort_chapters},
    html::{LAYOUT_CHANGED, first_text},
    http::{get_text, page},
};
use std::collections::HashMap;
use url::Url;

/// The domain changes often: every `anime-sama.*` link is mapped to this one.
const BASE: &str = "https://anime-sama.tv";

pub(super) fn target(path: &[&str]) -> Result<Target> {
    match path {
        ["catalogue", slug, kind, lang, ..] if kind.starts_with("scan") => Ok(Target {
            site: Site::AnimeSama,
            book_url: format!("{BASE}/catalogue/{slug}/{kind}/{lang}/"),
            chapter: None,
        }),
        _ => Err(
            "Ouvre la page de lecture du scan sur anime-sama, puis copie son URL. \
                  Elle ressemble à anime-sama.tv/catalogue/berserk/scan/vf/."
                .into(),
        ),
    }
}

pub(super) async fn fetch_book(client: &reqwest::Client, book_url: &str) -> Result<BookInfo> {
    let (site_title, counts) = fetch_counts(client, book_url).await?;
    Ok(BookInfo {
        title: display_title(&site_title),
        chapters: sort_chapters(counts.into_keys().collect()),
    })
}

pub(super) async fn fetch_pages(
    client: &reqwest::Client,
    book_url: &str,
    chapter: &str,
) -> Result<Vec<Url>> {
    let (site_title, mut counts) = fetch_counts(client, book_url).await?;
    let count = counts.remove(chapter).unwrap_or(0);
    Ok(page_urls(&site_title, chapter, count))
}

/// The title the site uses in its URLs, and the page count of each chapter.
async fn fetch_counts(
    client: &reqwest::Client,
    book_url: &str,
) -> Result<(String, HashMap<String, u32>)> {
    let html = get_text(client, page(book_url)?).await?;
    let site_title = first_text(&html, "#titreOeuvre").ok_or(LAYOUT_CHANGED)?;
    let counts = get_text(client, counts_url(&site_title)).await?;
    let counts = parse_counts(&counts)?;
    Ok((site_title, counts))
}

fn counts_url(site_title: &str) -> Url {
    let mut url = Url::parse(BASE).expect("constant URL");
    url.set_path("/s2/scans/get_nb_chap_et_img.php");
    url.query_pairs_mut().append_pair("oeuvre", site_title);
    url
}

fn parse_counts(json: &str) -> Result<HashMap<String, u32>> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|_| LAYOUT_CHANGED)?;
    let object = value.as_object().ok_or(LAYOUT_CHANGED)?;
    if object.contains_key("error") {
        return Err("anime-sama n'a pas encore d'images pour ce scan.".into());
    }
    Ok(object
        .iter()
        .filter(|(id, _)| is_chapter_id(id))
        .filter_map(|(id, n)| Some((id.clone(), u32::try_from(n.as_u64()?).ok()?)))
        .filter(|(_, n)| *n > 0)
        .collect())
}

fn page_urls(site_title: &str, chapter: &str, count: u32) -> Vec<Url> {
    (1..=count)
        .map(|n| {
            let mut url = Url::parse(BASE).expect("constant URL");
            url.path_segments_mut()
                .expect("https URL has a path")
                .extend(["s2", "scans", site_title, chapter, &format!("{n}.jpg")]);
            url
        })
        .collect()
}

fn display_title(site_title: &str) -> String {
    match site_title.strip_suffix(" Anglais") {
        Some(title) => format!("{title} (English)"),
        None => site_title.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_urls() {
        let counts = parse_counts(r#"{"1":2,"2":0,"../x":4}"#).unwrap();
        assert_eq!(counts, HashMap::from([("1".to_string(), 2)]));
        assert!(parse_counts(r#"{"error":"not found"}"#).is_err());
        let pages = page_urls("Fairy Tail", "1", 2);
        assert_eq!(
            pages[1].as_str(),
            "https://anime-sama.tv/s2/scans/Fairy%20Tail/1/2.jpg"
        );
        assert_eq!(display_title("One Piece Anglais"), "One Piece (English)");
    }
}
