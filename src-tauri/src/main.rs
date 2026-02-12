mod commands;
mod completion;
mod config;
mod config_store;
mod keyring_store;
mod sync;

use commands::clipboard::process_clipboard_image;
use commands::completion::get_completions;
use commands::config::{get_theme, set_theme};
use commands::files::{
    clear_recent_file_records, list_files_in_dir, list_recent_files, open_file,
    remove_recent_file_record, save_file,
};
use commands::github::{
    github_clone_repo, github_create_repo, github_device_flow_poll, github_device_flow_start,
    github_get_current_user, github_get_user_with_token, github_logout, github_open_in_browser,
    github_set_token, github_token_is_valid,
};
use commands::markdown::parse_markdown;
use commands::sync::{start_auto_sync, stop_auto_sync, sync_now};
use sync::SyncState;

fn main() {
    tauri::Builder::default()
        .manage(SyncState::new())
        .invoke_handler(tauri::generate_handler![
            parse_markdown,
            sync_now,
            start_auto_sync,
            stop_auto_sync,
            process_clipboard_image,
            get_completions,
            open_file,
            save_file,
            list_recent_files,
            remove_recent_file_record,
            clear_recent_file_records,
            list_files_in_dir,
            get_theme,
            set_theme,
            github_device_flow_start,
            github_device_flow_poll,
            github_token_is_valid,
            github_get_current_user,
            github_get_user_with_token,
            github_open_in_browser,
            github_logout,
            github_set_token,
            github_create_repo,
            github_clone_repo
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
