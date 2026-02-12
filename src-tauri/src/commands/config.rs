use crate::config_store::{load_config, save_config};
use tauri::AppHandle;

#[tauri::command]
pub fn get_theme(app: AppHandle) -> Result<Option<String>, String> {
    let config = load_config(&app)?;
    Ok(config.theme)
}

#[tauri::command]
pub fn set_theme(theme: String, app: AppHandle) -> Result<(), String> {
    let mut config = load_config(&app)?;
    config.theme = Some(theme);
    save_config(&app, &config)
}
