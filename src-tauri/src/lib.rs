mod cache;
mod commands;
mod covers;
mod download;
mod files;
mod pages;
mod pdf;
mod reader;
mod scheme;
mod sites;
mod state;
mod store;

use state::App;
use store::Store;
use tauri::{Manager, Theme, window::Color};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_asynchronous_uri_scheme_protocol(covers::SCHEME, |context, request, responder| {
            let handle = context.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                responder.respond(covers::serve(handle, request).await);
            });
        })
        .register_asynchronous_uri_scheme_protocol(pages::SCHEME, |context, request, responder| {
            let handle = context.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                responder.respond(pages::serve(handle, request).await);
            });
        })
        .setup(|app| {
            // Until the page is there, WebKit shows white. Same colours as the page's background
            // in `src/styles/_palette.scss`.
            for window in app.webview_windows().values() {
                let background = match window.theme()? {
                    Theme::Dark => Color(20, 29, 43, 255),
                    _ => Color(243, 247, 252, 255),
                };
                window.set_background_color(Some(background))?;
            }
            let paths = app.path();
            let downloads = paths.download_dir().or_else(|_| paths.home_dir())?;
            let store = Store::load(
                paths.app_config_dir()?.join("library.json"),
                downloads.join("scand"),
            )?;
            app.manage(App::new(sites::http_client(), store));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::library::load_library,
            commands::library::add_book,
            commands::library::remove_book,
            commands::library::open_book_folder,
            commands::reading::open_chapter,
            commands::reading::save_reading,
            commands::search::search,
            commands::search::list_versions,
            commands::search::load_summary,
            commands::settings::save_settings,
            commands::download::start_download,
            commands::download::cancel_download,
        ])
        .run(tauri::generate_context!())
        .expect("error while running scand");
}
