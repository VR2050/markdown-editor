use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EditorConfig {
    pub github_token: Option<String>,
    pub github_token_expires_at: Option<i64>,
    pub repo_path: Option<String>,
    pub recent_files: Vec<String>,
    pub theme: Option<String>,
}
