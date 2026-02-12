use crate::config_store::{
    add_recent_file, clear_recent_files, load_config, remove_recent_file,
};
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;

#[tauri::command]
pub fn open_file(path: String, app: AppHandle) -> Result<String, String> {
    let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let _ = add_recent_file(&app, &path);
    Ok(content)
}

#[tauri::command]
pub fn save_file(path: String, content: String, app: AppHandle) -> Result<(), String> {
    fs::write(&path, content).map_err(|e| e.to_string())?;
    let _ = add_recent_file(&app, &path);
    Ok(())
}

#[tauri::command]
pub fn list_recent_files(app: AppHandle) -> Result<Vec<String>, String> {
    let config = load_config(&app)?;
    Ok(config.recent_files)
}

#[tauri::command]
pub fn remove_recent_file_record(path: String, app: AppHandle) -> Result<Vec<String>, String> {
    remove_recent_file(&app, &path)
}

#[tauri::command]
pub fn clear_recent_file_records(app: AppHandle) -> Result<Vec<String>, String> {
    clear_recent_files(&app)
}

#[tauri::command]
pub fn list_files_in_dir(
    dir: String,
    markdown_only: Option<bool>,
    limit: Option<usize>,
) -> Result<Vec<String>, String> {
    let dir_path = PathBuf::from(&dir);
    if !dir_path.exists() {
        return Err("directory does not exist".to_string());
    }
    if !dir_path.is_dir() {
        return Err("path is not a directory".to_string());
    }

    let markdown_only = markdown_only.unwrap_or(false);
    let limit = limit.unwrap_or(200);

    let mut out = Vec::new();
    let entries = fs::read_dir(&dir_path).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if markdown_only {
            let ok = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|ext| matches!(ext, "md" | "markdown" | "mdx" | "txt"))
                .unwrap_or(false);
            if !ok {
                continue;
            }
        }
        out.push(path.to_string_lossy().to_string());
        if out.len() >= limit {
            break;
        }
    }

    out.sort();
    Ok(out)
}
