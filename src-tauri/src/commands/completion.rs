use crate::completion::search_completions;
use std::path::PathBuf;

#[tauri::command]
pub fn get_completions(
    workspace: String,
    prefix: String,
    limit: Option<usize>,
) -> Result<Vec<crate::completion::CompletionItem>, String> {
    let root = PathBuf::from(workspace);
    let limit = limit.unwrap_or(50);
    Ok(search_completions(&root, &prefix, limit))
}
