//! sushiscan.net: pages come from the JSON given to `ts_reader.run(…)`.
//!
//! A manga can be there by chapters, by volumes or both, with the same numbers. Each of these is
//! a book for scand: that of the volumes has the URL of the manga followed by `volumes/`, which
//! only scand knows.

use super::{
    BookInfo, Hit, Result, Site, Target, Unit, Version,
    chapters::{chapter_from_segment, is_chapter_id, sort_chapters},
    html::{LAYOUT_CHANGED, first_text, paragraphs, selector, summary},
    http::{get_bytes, get_text, page},
};
use scraper::Html;
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, PoisonError},
};
use url::Url;

const BASE: &str = "https://sushiscan.net";

/// Covers of the mangas found by the searches, by slug: nothing else gives them but the page of
/// the manga, which weighs close to 1 MB.
static COVERS: LazyLock<Mutex<HashMap<String, Url>>> = LazyLock::new(Mutex::default);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Chapters,
    Volumes,
}

impl Kind {
    fn book_url(self, slug: &str) -> String {
        match self {
            Self::Chapters => format!("{BASE}/catalogue/{slug}/"),
            Self::Volumes => format!("{BASE}/catalogue/{slug}/volumes/"),
        }
    }
}

pub(super) fn target(path: &[&str]) -> Result<Target> {
    let (slug, kind) = match path {
        ["catalogue", slug, "volumes", ..] => (slug, Kind::Volumes),
        ["catalogue", slug, ..] => (slug, Kind::Chapters),
        _ => return Err("Il manque le nom du manga dans l'URL.".into()),
    };
    Ok(Target {
        site: Site::SushiScan,
        book_url: kind.book_url(slug),
        chapter: path.last().and_then(|p| chapter_from_segment(p)),
    })
}

pub(super) async fn search(client: &reqwest::Client, query: &str) -> Result<Vec<Hit>> {
    let mut url = page(BASE)?;
    url.query_pairs_mut().append_pair("s", query);
    let found = parse_search(&get_text(client, url).await?)?;
    let mut covers = COVERS.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(found
        .into_iter()
        .map(|Found { slug, title, cover }| {
            let url = Kind::Chapters.book_url(&slug);
            covers.extend(cover.map(|cover| (slug, cover)));
            Hit {
                site: Site::SushiScan,
                url,
                title,
            }
        })
        .collect())
}

struct Found {
    slug: String,
    title: String,
    cover: Option<Url>,
}

fn parse_search(html: &str) -> Result<Vec<Found>> {
    let html = Html::parse_document(html);
    // Tells a search without results from a page that is no longer a search
    if html.select(&selector(".listupd")).next().is_none() {
        return Err(LAYOUT_CHANGED.into());
    }
    let image = selector("img[src]");
    Ok(html
        .select(&selector(".listupd .bsx a[href][title]"))
        .filter_map(|card| {
            Some(Found {
                slug: manga_slug(card.attr("href")?)?,
                title: card.attr("title")?.trim().to_string(),
                cover: card
                    .select(&image)
                    .next()
                    .and_then(|image| page(image.attr("src")?).ok()),
            })
        })
        .collect())
}

/// The slug in a link to the page of a manga.
fn manga_slug(link: &str) -> Option<String> {
    let url = Url::parse(link).ok()?;
    let mut path = url.path_segments()?;
    (path.next()? == "catalogue").then_some(())?;
    path.next().filter(|s| !s.is_empty()).map(String::from)
}

/// `None` when the path already says which book it is.
pub(super) async fn fetch_versions(
    client: &reqwest::Client,
    path: &[&str],
) -> Result<Option<Vec<Version>>> {
    match path {
        ["catalogue", slug] => {
            let html = get_text(client, manga_page(slug)?).await?;
            let versions = parse_versions(&html, slug);
            if versions.is_empty() {
                return Err("Aucun chapitre trouvé sur cette page.".into());
            }
            Ok(Some(versions))
        }
        // Slugs of chapters are not always built on that of the manga, but their page links to it
        [chapter] if *chapter != "catalogue" => {
            let html = get_text(client, page(&format!("{BASE}/{chapter}/"))?).await?;
            let url = parse_book_of_chapter(&html).ok_or(
                "Ouvre la page du manga sur sushiscan.net, puis copie son URL. \
                 Elle ressemble à sushiscan.net/catalogue/berserk/.",
            )?;
            Ok(Some(vec![Version {
                name: Site::SushiScan.name().into(),
                url,
            }]))
        }
        _ => Ok(None),
    }
}

fn parse_versions(html: &str, slug: &str) -> Vec<Version> {
    let releases = parse_releases(html);
    [(Kind::Chapters, "Chapitres"), (Kind::Volumes, "Volumes")]
        .into_iter()
        .filter(|(kind, _)| releases.iter().any(|r| r.kind == *kind))
        .map(|(kind, name)| Version {
            name: name.into(),
            url: kind.book_url(slug),
        })
        .collect()
}

/// The URL of the book a reading page belongs to, followed by its chapter, for `target`.
fn parse_book_of_chapter(html: &str) -> Option<String> {
    let title = first_text(html, "h1.entry-title")?;
    let (kind, id) = parse_label(title.rsplit(" : ").next()?)?;
    let slug = Html::parse_document(html)
        .select(&selector(".allc a[href]"))
        .find_map(|link| manga_slug(link.attr("href")?))?;
    Some(format!("{}chapitre-{id}", kind.book_url(&slug)))
}

fn manga_page(slug: &str) -> Result<Url> {
    page(&format!("{BASE}/catalogue/{slug}/"))
}

pub(super) fn is_volumes(book_url: &str) -> bool {
    book_url.starts_with(BASE)
        && split_book_url(book_url).is_ok_and(|(_, kind)| kind == Kind::Volumes)
}

/// The page of the manga a book is on, and which of its two lists the book is.
fn split_book_url(book_url: &str) -> Result<(Url, Kind)> {
    match book_url.strip_suffix("volumes/") {
        Some(manga) if manga != format!("{BASE}/catalogue/") => Ok((page(manga)?, Kind::Volumes)),
        _ => Ok((page(book_url)?, Kind::Chapters)),
    }
}

pub(super) async fn fetch_cover(client: &reqwest::Client, slug: &str) -> Result<Vec<u8>> {
    let known = COVERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(slug)
        .cloned();
    let url = match known {
        Some(url) => url,
        None => {
            let html = get_text(client, manga_page(slug)?).await?;
            parse_cover(&html).ok_or(LAYOUT_CHANGED)?
        }
    };
    get_bytes(client, url).await
}

pub(super) async fn fetch_summary(client: &reqwest::Client, slug: &str) -> Result<Option<String>> {
    let html = get_text(client, manga_page(slug)?).await?;
    Ok(summary(&paragraphs(&html, "[itemprop='description'] p")))
}

fn parse_cover(html: &str) -> Option<Url> {
    Html::parse_document(html)
        .select(&selector(".thumb img[src]"))
        .find_map(|image| page(image.attr("src")?).ok())
}

pub(super) async fn fetch_book(client: &reqwest::Client, book_url: &str) -> Result<BookInfo> {
    let (manga, kind) = split_book_url(book_url)?;
    parse_book(&get_text(client, manga).await?, kind)
}

fn parse_book(html: &str, kind: Kind) -> Result<BookInfo> {
    let title = first_text(html, "h1.entry-title").ok_or(LAYOUT_CHANGED)?;
    Ok(BookInfo {
        title: match kind {
            Kind::Chapters => title,
            Kind::Volumes => format!("{title} (volumes)"),
        },
        chapters: sort_chapters(
            parse_releases(html)
                .into_iter()
                .filter(|r| r.kind == kind)
                .map(|r| r.id)
                .collect(),
        ),
    })
}

/// A chapter or a volume in the list of a manga.
struct Release {
    kind: Kind,
    id: String,
    url: Url,
}

fn parse_releases(html: &str) -> Vec<Release> {
    let link = selector("a[href]");
    Html::parse_document(html)
        .select(&selector("#chapterlist li[data-num]"))
        .filter_map(|item| {
            let (kind, id) = parse_label(item.attr("data-num")?)?;
            let url = page(item.select(&link).next()?.attr("href")?).ok()?;
            Some(Release { kind, id, url })
        })
        .collect()
}

/// "Chapitre 340.2" or "Volume 12".
fn parse_label(label: &str) -> Option<(Kind, String)> {
    let mut words = label.split_whitespace();
    let kind = match words.next()? {
        "Chapitre" => Kind::Chapters,
        "Volume" => Kind::Volumes,
        _ => return None,
    };
    let id = words.next().filter(|id| is_chapter_id(id))?;
    Some((kind, id.to_string()))
}

/// Goes through the page of the manga, because the URL of a chapter cannot be guessed:
/// `1-blue-lock` has `blue-lock-chapitre-340-2` and `blue-lock-vol-1`.
pub(super) async fn fetch_pages(
    client: &reqwest::Client,
    book_url: &str,
    chapter: &str,
) -> Result<Vec<Url>> {
    let (manga, kind) = split_book_url(book_url)?;
    let release = parse_releases(&get_text(client, manga).await?)
        .into_iter()
        .find(|r| r.kind == kind && r.id == chapter)
        .ok_or_else(|| {
            let unit = Unit::of(book_url).name();
            format!("Le {unit} {chapter} n'est plus sur sushiscan.net.")
        })?;
    parse_pages(&get_text(client, release.url).await?)
}

#[derive(Deserialize)]
struct Reader {
    sources: Vec<Source>,
}

#[derive(Deserialize)]
struct Source {
    images: Vec<String>,
}

fn parse_pages(html: &str) -> Result<Vec<Url>> {
    let (_, json) = html.split_once("ts_reader.run(").ok_or(LAYOUT_CHANGED)?;
    // Reads one value and leaves the rest of the page alone
    let reader: Reader = serde_json::Deserializer::from_str(json)
        .into_iter()
        .next()
        .and_then(|reader| reader.ok())
        .ok_or(LAYOUT_CHANGED)?;
    // The sources are copies of the same pages
    reader
        .sources
        .into_iter()
        .map(|source| source.images)
        .find(|images| !images.is_empty())
        .unwrap_or_default()
        .iter()
        .map(|image| page(image.trim()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANGA: &str = r#"<div class="thumb"><img src="https://sushiscan.net/wp-content/uploads/BL.jpg"></div>
        <h1 class="entry-title">Blue Lock</h1><div id="chapterlist"><ul>
        <li data-num="Chapitre 340.2"><a href="https://sushiscan.net/blue-lock-chapitre-340-2/">a</a></li>
        <li data-num="Chapitre 2"><a href="https://sushiscan.net/blue-lock-chapitre-2/">a</a></li>
        <li data-num="Chapitre ../1"><a href="https://sushiscan.net/x/">a</a></li>
        <li data-num="Volume 2"><a href="https://sushiscan.net/blue-lock-vol-2/">a</a></li></ul></div>"#;

    #[test]
    fn search_results() {
        let html = r#"<div class="listupd"><div class="bsx">
            <a href="https://sushiscan.net/catalogue/one-piece-doors/" title="One Piece &#8211; Doors!">
            <img src="https://sushiscan.net/wp-content/uploads/Doors.jpg?ver=1"></a></div></div>
            <div id="sidebar"><a href="https://sushiscan.net/catalogue/berserk/" title="Berserk"></a></div>"#;
        let found = parse_search(html).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].slug, "one-piece-doors");
        assert_eq!(found[0].title, "One Piece – Doors!");
        assert!(found[0].cover.is_some());
        assert!(
            parse_search(r#"<div class="listupd"></div>"#)
                .unwrap()
                .is_empty()
        );
        assert!(parse_search("<html></html>").is_err());
    }

    #[test]
    fn chapters_and_volumes_are_two_books() {
        let versions: Vec<_> = parse_versions(MANGA, "1-blue-lock")
            .into_iter()
            .map(|v| (v.name, v.url))
            .collect();
        let manga = "https://sushiscan.net/catalogue/1-blue-lock/";
        assert_eq!(
            versions,
            [
                ("Chapitres".into(), manga.into()),
                ("Volumes".into(), format!("{manga}volumes/")),
            ]
        );
        for (_, url) in versions {
            let (page, kind) = split_book_url(&url).unwrap();
            assert_eq!(page.as_str(), manga);
            assert_eq!(kind.book_url("1-blue-lock"), url);
        }

        let chapters = parse_book(MANGA, Kind::Chapters).unwrap();
        assert_eq!(chapters.title, "Blue Lock");
        assert_eq!(chapters.chapters, ["2", "340.2"]);
        let volumes = parse_book(MANGA, Kind::Volumes).unwrap();
        assert_eq!(volumes.title, "Blue Lock (volumes)");
        assert_eq!(volumes.chapters, ["2"]);
        assert!(parse_cover(MANGA).unwrap().path().ends_with("/BL.jpg"));
    }

    #[test]
    fn a_reading_page_leads_to_its_book() {
        let html = |label| {
            format!(
                r#"<h1 class="entry-title">Re : Zero : {label}</h1><div class="allc">
                <a href="https://sushiscan.net/catalogue/1-re-zero/">Re : Zero</a></div>"#
            )
        };
        let url = parse_book_of_chapter(&html("Volume 3")).unwrap();
        let target = super::super::parse_url(&url).unwrap();
        assert_eq!(
            target.book_url,
            "https://sushiscan.net/catalogue/1-re-zero/volumes/"
        );
        assert_eq!(target.chapter.as_deref(), Some("3"));
        assert!(parse_book_of_chapter("<html></html>").is_none());
    }

    #[test]
    fn pages_of_the_first_source_that_has_some() {
        let html = r#"<script>ts_reader.run({"post_id":1,"sources":[{"source":"1","images":[]},
            {"source":"2","images":["https:\/\/c.sushiscan.net\/uploads97\/a-01.webp"]}]});</script><p>"#;
        let pages = parse_pages(html).unwrap();
        assert_eq!(
            pages[0].as_str(),
            "https://c.sushiscan.net/uploads97/a-01.webp"
        );
        assert!(parse_pages("<html></html>").is_err());
    }
}
