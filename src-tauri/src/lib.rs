mod commands;
mod download;
mod files;
mod pdf;
mod reader;
mod sites;
mod state;
mod store;

use state::App;
use store::Store;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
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
            commands::settings::save_settings,
            commands::download::start_download,
            commands::download::cancel_download,
        ])
        .run(tauri::generate_context!())
        .expect("error while running scand");
}
