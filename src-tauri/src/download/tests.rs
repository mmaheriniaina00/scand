use super::{chapter::save_chapter, *};
use crate::sites;
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    sync::Mutex,
};
use url::Url;

/// Tiny local server: `/ok*` is an image, `/html*` a web page, anything else a 404.
fn serve() -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut buffer = [0; 2048];
            let n = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..n]).to_string();
            let (status, kind) = match request.split(' ').nth(1).unwrap_or("") {
                p if p.starts_with("/ok") => ("200 OK", "image/jpeg"),
                p if p.starts_with("/html") => ("200 OK", "text/html"),
                _ => ("404 Not Found", "text/html"),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndata"
            );
        }
    });
    Url::parse(&base).unwrap()
}

async fn save(paths: &[&str], output: &Path, delete: bool) -> (Result<(), Failure>, Vec<Event>) {
    let base = serve();
    let pages: Vec<Url> = paths.iter().map(|p| base.join(p).unwrap()).collect();
    let settings = Settings {
        output_dir: output.into(),
        delete_images_after_cbz: delete,
        ..Settings::default()
    };
    let events = Mutex::new(Vec::new());
    let emit = |e| events.lock().unwrap().push(e);
    let result = save_chapter(&sites::http_client(), "A", "1", &pages, &settings, &emit).await;
    (result, events.into_inner().unwrap())
}

#[tokio::test]
async fn complete_chapter_becomes_a_cbz() {
    let tmp = tempfile::tempdir().unwrap();
    let (result, events) = save(&["ok1.jpg", "ok2.webp"], tmp.path(), true).await;
    assert!(result.is_ok());
    assert_eq!(
        events.last(),
        Some(&Event::Pages {
            chapter: "1".into(),
            done: 2,
            total: 2
        })
    );
    assert!(files::cbz_path(tmp.path(), "A", "1").exists());
    assert!(!files::chapter_dir(tmp.path(), "A", "1").exists());
}

#[tokio::test]
async fn missing_page_keeps_images_numbering_and_makes_no_cbz() {
    let tmp = tempfile::tempdir().unwrap();
    let (result, _) = save(
        &["ok1.jpg", "gone.jpg", "html3.jpg", "ok4.jpg"],
        tmp.path(),
        true,
    )
    .await;
    let failure = result.err().unwrap();
    assert!(failure.partial);
    assert!(
        failure.message.contains("2 page(s) sur 4"),
        "{}",
        failure.message
    );
    let dir = files::chapter_dir(tmp.path(), "A", "1");
    assert!(dir.join("001.jpg").exists());
    assert!(!dir.join("003.jpg").exists());
    assert!(dir.join("004.jpg").exists());
    assert!(!files::cbz_path(tmp.path(), "A", "1").exists());
}

#[tokio::test]
async fn bundling_replaces_chapter_cbz_and_removes_images() {
    let tmp = tempfile::tempdir().unwrap();
    let settings = Settings {
        output_dir: tmp.path().into(),
        single_cbz: true,
        ..Settings::default()
    };
    let pages = [serve().join("ok1.jpg").unwrap()];
    let client = sites::http_client();
    let saved = save_chapter(&client, "A", "1", &pages, &settings, &|_| {}).await;
    assert!(saved.is_ok());
    assert!(!files::cbz_path(tmp.path(), "A", "1").exists());

    let job = Job {
        site: Site::ScanVf,
        book_url: "https://invalid.invalid".into(),
        title: "A".into(),
        chapters: vec!["1".into()],
        all_chapters: vec!["1".into()],
        page_counts: HashMap::new(),
        settings,
    };
    bundle(&job, vec!["1".into()]).await.unwrap();
    assert!(files::bundle_path(tmp.path(), "A").exists());
    assert!(!files::chapter_dir(tmp.path(), "A", "1").exists());
}

#[tokio::test]
async fn cancelled_job_stops_without_starting() {
    let cancel = CancellationToken::new();
    cancel.cancel();
    let job = Job {
        site: Site::ScanVf,
        book_url: "https://invalid.invalid".into(),
        title: "A".into(),
        chapters: vec!["1".into()],
        all_chapters: vec!["1".into()],
        page_counts: HashMap::new(),
        settings: Settings::default(),
    };
    let events = Mutex::new(Vec::new());
    run(&sites::http_client(), &job, &cancel, &|e| {
        events.lock().unwrap().push(e)
    })
    .await;
    assert_eq!(
        events.into_inner().unwrap(),
        [Event::Finished {
            cancelled: true,
            error: None
        }]
    );
}

/// Talks to the real sites: `cargo test -- --ignored`
#[tokio::test]
#[ignore = "network"]
async fn live_chapter_to_cbz() {
    let tmp = tempfile::tempdir().unwrap();
    let job = Job {
        site: Site::SushiScan,
        book_url: "https://sushiscan.net/catalogue/one-piece/".into(),
        title: "One Piece".into(),
        chapters: vec!["1180".into(), "99999".into()],
        all_chapters: vec!["1180".into()],
        page_counts: HashMap::new(),
        settings: Settings {
            output_dir: tmp.path().into(),
            ..Settings::default()
        },
    };
    let events = Mutex::new(Vec::new());
    let cancel = CancellationToken::new();
    run(&sites::http_client(), &job, &cancel, &|e| {
        events.lock().unwrap().push(e)
    })
    .await;
    let events = events.into_inner().unwrap();
    assert!(
        events.contains(&Event::ChapterDone {
            chapter: "1180".into()
        }),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ChapterFailed { partial: false, .. }))
    );
    let cbz = files::cbz_path(tmp.path(), "One Piece", "1180");
    let zip = zip::ZipArchive::new(std::fs::File::open(cbz).unwrap()).unwrap();
    assert_eq!(zip.len(), 15);
}
