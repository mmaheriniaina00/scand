//! anime-sama: page counts come from a JSON endpoint keyed by the exact `#titreOeuvre`
//! title, and image URLs are built from them.
//!
//! A manga has one page of its own, which lists its scans: often one, sometimes several
//! (colour, black and white). Each of these is a book for scand.

use super::{
    BookInfo, Hit, Result, Site, Target, Version,
    chapters::{is_chapter_id, sort_chapters},
    html::{LAYOUT_CHANGED, paragraphs, selector, summary},
    http::{get_bytes, get_text, page},
};
use scraper::Html;
use std::collections::HashMap;
use url::Url;

/// The domain changes often: every `anime-sama.*` link is mapped to this one.
const BASE: &str = "https://anime-sama.tv";
const COVERS: &str = "https://cdn.jsdelivr.net/gh/Anime-Sama/IMG@img/contenu/thumb/";
/// Not "l'anime" alone, which is also a verb: « la haine qui l'anime ».
const ABOUT_ANIME: [&str; 3] = ["série animée", "adaptation animée", "dessin animé"];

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

/// The slug of a link to the manga itself, or to its anime, rather than to one of its scans.
pub(super) fn manga_slug<'a>(path: &[&'a str]) -> Option<&'a str> {
    match path {
        ["catalogue", _, kind, _, ..] if kind.starts_with("scan") => None,
        ["catalogue", slug, ..] => Some(slug),
        _ => None,
    }
}

pub(super) async fn search(client: &reqwest::Client, query: &str) -> Result<Vec<Hit>> {
    let mut url = page(&format!("{BASE}/catalogue/"))?;
    url.query_pairs_mut()
        .append_pair("type[]", "Scans")
        .append_pair("search", query);
    parse_search(&get_text(client, url).await?)
}

fn parse_search(html: &str) -> Result<Vec<Hit>> {
    let html = Html::parse_document(html);
    // Tells a search without results from a page that is no longer the catalogue
    if html
        .select(&selector("#catalogueRecherche"))
        .next()
        .is_none()
    {
        return Err(LAYOUT_CHANGED.into());
    }
    Ok(html
        .select(&selector(".as-carte-oeuvre[data-url][data-nom]"))
        .filter_map(|card| {
            Some(Hit {
                site: Site::AnimeSama,
                url: format!("{BASE}{}", card.attr("data-url")?),
                title: card.attr("data-nom")?.trim().to_string(),
            })
        })
        .collect())
}

pub(super) async fn fetch_versions(client: &reqwest::Client, slug: &str) -> Result<Vec<Version>> {
    let html = get_text(client, manga_page(slug)?).await?;
    let versions = parse_versions(&html, slug);
    if versions.is_empty() {
        return Err("anime-sama n'a pas de scans pour ce manga, seulement l'anime.".into());
    }
    Ok(versions)
}

fn manga_page(slug: &str) -> Result<Url> {
    page(&format!("{BASE}/catalogue/{slug}/"))
}

/// The scans are written by a script, one `panneauScan("name", "scan/vf");` per line. Lines
/// that are commented out are scans the site has hidden.
fn parse_versions(html: &str, slug: &str) -> Vec<Version> {
    html.lines()
        .filter_map(|line| {
            let mut quoted = line.trim().strip_prefix("panneauScan(\"")?.split('"');
            let (name, path) = (quoted.next()?, quoted.nth(1)?);
            path.starts_with("scan").then(|| Version {
                name: name.to_string(),
                url: format!("{BASE}/catalogue/{slug}/{path}/"),
            })
        })
        .collect()
}

/// Covers are named after the slug, save for a few: the page of the manga has their real name.
pub(super) async fn fetch_cover(client: &reqwest::Client, slug: &str) -> Result<Vec<u8>> {
    let usual = page(&format!("{COVERS}{slug}.webp"))?;
    if let Ok(cover) = get_bytes(client, usual).await {
        return Ok(cover);
    }
    let html = get_text(client, manga_page(slug)?).await?;
    get_bytes(client, parse_cover(&html).ok_or(LAYOUT_CHANGED)?).await
}

pub(super) async fn fetch_summary(client: &reqwest::Client, slug: &str) -> Result<Option<String>> {
    let html = get_text(client, manga_page(slug)?).await?;
    Ok(parse_summary(&html))
}

/// The site has one page for a manga and its anime, and some summaries go on about the latter: the
/// story stops there. The first paragraph always stays, so that a summary is never lost.
fn parse_summary(html: &str) -> Option<String> {
    let all = paragraphs(html, "#synopsisText");
    let is_on_anime = |text: &String| {
        let text = text.to_lowercase();
        ABOUT_ANIME.iter().any(|words| text.contains(words))
    };
    let story = all.iter().skip(1).take_while(|text| !is_on_anime(text));
    summary(&all[..all.len().min(1 + story.count())])
}

fn parse_cover(html: &str) -> Option<Url> {
    let (_, rest) = html.split_once("var OE_IMG = ")?;
    let url: String = serde_json::from_str(rest.split_once(';')?.0).ok()?;
    page(&url).ok().filter(|_| url.starts_with(COVERS))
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
    let site_title = parse_title(&html).ok_or(LAYOUT_CHANGED)?;
    let counts = get_text(client, counts_url(&site_title)).await?;
    let counts = parse_counts(&counts)?;
    Ok((site_title, counts))
}

/// Left as it is: a few titles end with a space, and the site only knows them with it.
fn parse_title(html: &str) -> Option<String> {
    let title: String = Html::parse_document(html)
        .select(&selector("#titreOeuvre"))
        .next()?
        .text()
        .collect();
    (!title.trim().is_empty()).then_some(title)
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
    let site_title = site_title.trim();
    match site_title.strip_suffix(" Anglais") {
        Some(title) => format!("{title} (English)"),
        None => site_title.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_results() {
        let html = r#"<input id="catalogueRecherche"><div class="as-carte as-carte-oeuvre"
            data-url="/catalogue/sergeants-dragon/" data-nom="Sergeant&#039;s Dragon "></div>"#;
        let hits = parse_search(html).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Sergeant's Dragon");
        assert_eq!(
            hits[0].url,
            "https://anime-sama.tv/catalogue/sergeants-dragon/"
        );
        assert!(parse_search("<html></html>").is_err());
    }

    #[test]
    fn summaries_stop_at_the_anime() {
        let parse = |text: &str| parse_summary(&format!(r#"<p id="synopsisText">{text}</p>"#));
        let story = "Guts est un mercenaire.\n\nLa haine l'anime.";
        let kept = "Guts est un mercenaire.\nLa haine l'anime.";
        assert_eq!(parse(story).unwrap(), kept);
        let long = format!("{story}\n\nLa Série animée a 25 épisodes.\n\nElle est crue.");
        assert_eq!(parse(&long).unwrap(), kept);
        let only = "Une série animée de 1997.";
        assert_eq!(parse(only).unwrap(), only);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn versions_and_cover_of_a_manga() {
        let html = r#"var OE_IMG = "https:\/\/cdn.jsdelivr.net\/gh\/Anime-Sama\/IMG@img\/contenu\/thumb\/a0.webp";
            function panneauScan(nom, url) { oePanneau(nom, url, true); }
            /*panneauScan("nom", "url"); -> on en met autant qu'on veut*/
            panneauAnime("Saison 1", "saison1/vostfr");
            panneauScan("Scans (couleur)", "scan/vf");
            //panneauScan("Scans (caché)", "scan_cache/vf");
            panneauScan("Scans (noir et blanc)", "scan_noir-et-blanc/vf");"#;
        let versions: Vec<_> = parse_versions(html, "a")
            .into_iter()
            .map(|v| (v.name, v.url))
            .collect();
        let url = |kind: &str| format!("https://anime-sama.tv/catalogue/a/{kind}/vf/");
        assert_eq!(
            versions,
            [
                ("Scans (couleur)".into(), url("scan")),
                ("Scans (noir et blanc)".into(), url("scan_noir-et-blanc")),
            ]
        );
        assert_eq!(
            parse_cover(html).unwrap().as_str(),
            format!("{COVERS}a0.webp")
        );
        assert_eq!(
            parse_cover(r#"var OE_IMG = "https://example.com/a.webp";"#),
            None
        );
    }

    #[test]
    fn a_title_keeps_its_last_space_for_the_site() {
        let title = parse_title(r#"<h1 id="titreOeuvre">Dragon Ball Super </h1>"#).unwrap();
        assert_eq!(title, "Dragon Ball Super ");
        assert_eq!(display_title(&title), "Dragon Ball Super");
        assert_eq!(
            page_urls(&title, "1", 1)[0].as_str(),
            "https://anime-sama.tv/s2/scans/Dragon%20Ball%20Super%20/1/1.jpg"
        );
    }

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
