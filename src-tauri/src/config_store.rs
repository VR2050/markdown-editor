use crate::config::EditorConfig;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const CONFIG_FILE: &str = "config.json";

fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?;
    Ok(base.join(CONFIG_FILE))
}

pub fn load_config(app: &AppHandle) -> Result<EditorConfig, String> {
    let path = config_path(app)?;
    if !path.exists() {
        return Ok(EditorConfig::default());
    }
    let data = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str::<EditorConfig>(&data).map_err(|e| e.to_string())
}

pub fn save_config(app: &AppHandle, config: &EditorConfig) -> Result<(), String> {
    let path = config_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(&path, data).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn add_recent_file(app: &AppHandle, path: &str) -> Result<Vec<String>, String> {
    let mut config = load_config(app)?;
    config.recent_files.retain(|p| p != path);
    config.recent_files.insert(0, path.to_string());
    if config.recent_files.len() > 10 {
        config.recent_files.truncate(10);
    }
    save_config(app, &config)?;
    Ok(config.recent_files)
}

pub fn remove_recent_file(app: &AppHandle, path: &str) -> Result<Vec<String>, String> {
    let mut config = load_config(app)?;
    config.recent_files.retain(|p| p != path);
    save_config(app, &config)?;
    Ok(config.recent_files)
}

pub fn clear_recent_files(app: &AppHandle) -> Result<Vec<String>, String> {
    let mut config = load_config(app)?;
    config.recent_files.clear();
    save_config(app, &config)?;
    Ok(config.recent_files)
}

pub fn get_github_token_expiry(app: &AppHandle) -> Result<Option<i64>, String> {
    let config = load_config(app)?;
    Ok(config.github_token_expires_at)
}

pub fn set_github_token_expiry(app: &AppHandle, expires_at: Option<i64>) -> Result<(), String> {
    let mut config = load_config(app)?;
    config.github_token_expires_at = expires_at;
    save_config(app, &config)
}
