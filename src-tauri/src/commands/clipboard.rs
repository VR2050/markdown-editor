use arboard::Clipboard;
use base64::{engine::general_purpose, Engine as _};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
pub struct ClipboardImagePayload {
    pub markdown: String,
    pub rel_path: String,
    pub abs_path: String,
    pub data_url: String,
}

#[tauri::command]
pub fn process_clipboard_image(
    assets_dir: Option<String>,
    base_dir: Option<String>,
    app: AppHandle,
) -> Result<Option<ClipboardImagePayload>, String> {
    let mut clipboard = Clipboard::new().map_err(|e| e.to_string())?;
    let image = match clipboard.get_image() {
        Ok(img) => img,
        Err(_) => return Ok(None),
    };

    let app_base = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    let assets_dir = assets_dir.unwrap_or_else(|| "assets".to_string());
    let base = base_dir
        .map(PathBuf::from)
        .unwrap_or(app_base);
    let mut dir = PathBuf::from(&assets_dir);
    if dir.is_relative() {
        dir = base.join(&dir);
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let filename = format!("{}.png", Uuid::new_v4());
    let abs_path = dir.join(&filename);

    save_rgba_png(
        &abs_path,
        image.width as u32,
        image.height as u32,
        &image.bytes,
    )
    .map_err(|e| e.to_string())?;

    let rel_path = format!("{}/{}", assets_dir.trim_end_matches('/'), filename);
    let markdown = format!("![]({})", rel_path);

    let bytes = fs::read(&abs_path).map_err(|e| e.to_string())?;
    let data_url = format!(
        "data:image/png;base64,{}",
        general_purpose::STANDARD.encode(bytes)
    );

    Ok(Some(ClipboardImagePayload {
        markdown,
        rel_path,
        abs_path: abs_path.to_string_lossy().to_string(),
        data_url,
    }))
}

fn save_rgba_png(path: &PathBuf, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "invalid image buffer".to_string())?;
    img.save(path).map_err(|e| e.to_string())
}
