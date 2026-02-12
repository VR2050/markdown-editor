use crate::sync::{sync_to_github, ConflictStrategy, SyncState};
use tauri::{AppHandle, State};

#[tauri::command]
pub fn sync_now(
    repo_path: String,
    strategy: Option<String>,
    token: Option<String>,
    app: AppHandle,
) -> Result<(), String> {
    let strategy = ConflictStrategy::from_str(strategy.as_deref());
    let token = resolve_token(token, &app)?;
    sync_to_github(&repo_path, &token, strategy)
}

#[tauri::command]
pub async fn start_auto_sync(
    repo_path: String,
    strategy: Option<String>,
    token: Option<String>,
    state: State<'_, SyncState>,
    app: AppHandle,
) -> Result<(), String> {
    let strategy = ConflictStrategy::from_str(strategy.as_deref());
    let token = resolve_token(token, &app)?;
    state.start(repo_path, strategy, token).await
}

#[tauri::command]
pub async fn stop_auto_sync(state: State<'_, SyncState>) -> Result<(), String> {
    state.stop().await
}

fn resolve_token(token: Option<String>, app: &AppHandle) -> Result<String, String> {
    crate::commands::github::resolve_token_input(token, app)
        .map_err(|e| e)
}
