use crate::{state::App, store::Settings};
use tauri::State;

#[tauri::command]
pub fn save_settings(app: State<'_, App>, settings: Settings) -> Result<(), String> {
    if !settings.output_dir.is_absolute() {
        return Err("Choisis un dossier de téléchargement.".into());
    }
    let mut store = app.store();
    store.data.settings = settings;
    store.save()
}
