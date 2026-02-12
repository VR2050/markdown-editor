use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::error::Error as StdError;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

type AnyResult<T> = Result<T, String>;

const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const API_BASE: &str = "https://api.github.com";
const LOGIN_TTL_SECS: i64 = 30 * 24 * 60 * 60;
static SESSION_TOKEN: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static ACTIVE_POLLS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

#[derive(Debug, Serialize, Deserialize)]
pub struct DeviceFlowResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeviceFlowPollResponse {
    access_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
    interval: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RepoInfo {
    pub full_name: String,
    pub clone_url: String,
    pub html_url: String,
    pub ssh_url: String,
    pub default_branch: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GithubUser {
    pub login: String,
    pub name: Option<String>,
    pub avatar_url: String,
    pub html_url: String,
}

#[derive(Debug, Serialize)]
struct CreateRepoRequest {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    private: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auto_init: Option<bool>,
}

fn github_client() -> AnyResult<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent("markdown-editor")
        .http1_only()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20));

    if let Ok(proxy) = std::env::var("GITHUB_PROXY") {
        builder = builder
            .proxy(reqwest::Proxy::all(proxy).map_err(|e| e.to_string())?);
    } else if std::env::var("GITHUB_NO_PROXY").ok().as_deref() == Some("1") {
        builder = builder.no_proxy();
    }

    builder.build().map_err(|e| e.to_string())
}

fn format_reqwest_error(err: reqwest::Error) -> String {
    let mut msg = err.to_string();
    if err.is_timeout() {
        msg.push_str(" (timeout)");
    }
    if err.is_connect() {
        msg.push_str(" (connect)");
    }
    if let Some(status) = err.status() {
        msg.push_str(&format!(" (status={})", status.as_u16()));
    }
    if let Some(source) = StdError::source(&err) {
        msg.push_str(&format!(" (source={})", source));
    }
    msg
}

fn session_token_slot() -> &'static Mutex<Option<String>> {
    SESSION_TOKEN.get_or_init(|| Mutex::new(None))
}

fn set_session_token(token: String) {
    if let Ok(mut guard) = session_token_slot().lock() {
        *guard = Some(token);
    }
}

fn get_session_token() -> Option<String> {
    session_token_slot().lock().ok().and_then(|g| g.clone())
}

fn clear_session_token() {
    if let Ok(mut guard) = session_token_slot().lock() {
        *guard = None;
    }
}

fn active_polls_slot() -> &'static Mutex<HashSet<String>> {
    ACTIVE_POLLS.get_or_init(|| Mutex::new(HashSet::new()))
}

fn sanitize_token_input(token: String) -> Option<String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn persist_token_best_effort(token: &str) {
    if let Err(err) = crate::keyring_store::store_github_token(token) {
        println!("[github_token] keyring store warning: {}", err);
    }
}

fn now_unix_secs() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_secs() as i64,
        Err(_) => 0,
    }
}

fn mark_login_expiry_best_effort(app: &AppHandle) {
    let expires_at = now_unix_secs() + LOGIN_TTL_SECS;
    if let Err(err) = crate::config_store::set_github_token_expiry(app, Some(expires_at)) {
        println!("[github_token] set expiry warning: {}", err);
    }
}

fn clear_login_expiry_best_effort(app: &AppHandle) {
    if let Err(err) = crate::config_store::set_github_token_expiry(app, None) {
        println!("[github_token] clear expiry warning: {}", err);
    }
}

fn maybe_expire_login(app: &AppHandle) -> bool {
    let expiry = match crate::config_store::get_github_token_expiry(app) {
        Ok(v) => v,
        Err(err) => {
            println!("[github_token] read expiry warning: {}", err);
            None
        }
    };
    let now = now_unix_secs();
    match expiry {
        Some(ts) if ts <= now => {
            println!("[github_token] token expired, clearing persisted auth");
            clear_session_token();
            let _ = crate::keyring_store::delete_github_token();
            clear_login_expiry_best_effort(app);
            true
        }
        Some(_) => false,
        None => {
            // Migration: existing persistent token without expiry gets a 30-day TTL from now.
            if get_session_token().is_some() {
                mark_login_expiry_best_effort(app);
            } else if crate::keyring_store::read_github_token()
                .ok()
                .flatten()
                .is_some()
            {
                mark_login_expiry_best_effort(app);
            }
            false
        }
    }
}

fn read_token(app: &AppHandle) -> AnyResult<String> {
    if maybe_expire_login(app) {
        return Err("github token expired. Please login again.".to_string());
    }

    // Session token is the primary runtime source; keyring is persistence fallback.
    if let Some(token) = get_session_token() {
        return Ok(token);
    }

    match crate::keyring_store::read_github_token() {
        Ok(Some(token)) => {
            set_session_token(token.clone());
            mark_login_expiry_best_effort(app);
            Ok(token)
        }
        Ok(None) => Err("github token not found. Please login first.".to_string()),
        Err(err) => {
            println!("[github_token] keyring read warning: {}", err);
            Err("github token not found. Please login first.".to_string())
        }
    }
}

pub(crate) fn resolve_token_input(token: Option<String>, app: &AppHandle) -> AnyResult<String> {
    if let Some(token) = token.and_then(sanitize_token_input) {
        set_session_token(token.clone());
        persist_token_best_effort(&token);
        mark_login_expiry_best_effort(app);
        return Ok(token);
    }
    read_token(app)
}

fn user_from_token<'a>(
    client: &'a reqwest::Client,
    token: &'a str,
) -> impl std::future::Future<Output = AnyResult<GithubUser>> + 'a {
    async move {
        let resp = client
            .get(format!("{API_BASE}/user"))
            .header("Accept", "application/vnd.github+json")
            .bearer_auth(token)
            .send()
            .await
            .map_err(format_reqwest_error)?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("get current user failed: {}", body));
        }

        resp.json::<GithubUser>().await.map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub async fn github_device_flow_start(
    client_id: String,
    scope: Option<String>,
) -> AnyResult<DeviceFlowResponse> {
    let scope = scope.unwrap_or_else(|| "repo".to_string());
    println!(
        "[github_device_flow_start] client_id_len={} scope={}",
        client_id.len(),
        scope
    );
    let client = github_client()?;
    println!("[github_device_flow_start] POST {}", DEVICE_CODE_URL);
    let resp = client
        .post(DEVICE_CODE_URL)
        .header("Accept", "application/json")
        .form(&[("client_id", client_id), ("scope", scope)])
        .send()
        .await
        .map_err(format_reqwest_error)?;

    let status = resp.status();
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    println!(
        "[github_device_flow_start] status={} content-type={}",
        status.as_u16(),
        content_type
    );

    if !status.is_success() || !content_type.contains("application/json") {
        let body = resp.text().await.unwrap_or_default();
        let snippet: String = body.chars().take(800).collect();
        println!(
            "[github_device_flow_start] error-body-snippet={}",
            snippet
        );
        return Err(format!(
            "device flow start failed: status={} content-type={} body={}",
            status.as_u16(),
            content_type,
            snippet
        ));
    }

    let payload = resp
        .json::<DeviceFlowResponse>()
        .await
        .map_err(|e| e.to_string())?;

    println!(
        "[github_device_flow_start] ok user_code={} interval={} expires_in={}",
        payload.user_code,
        payload.interval,
        payload.expires_in
    );

    Ok(payload)
}

#[tauri::command]
pub async fn github_device_flow_poll(
    client_id: String,
    device_code: String,
    interval: u64,
    timeout: u64,
    app: AppHandle,
) -> AnyResult<String> {
    {
        let mut active = active_polls_slot()
            .lock()
            .map_err(|_| "device flow poll lock poisoned".to_string())?;
        if !active.insert(device_code.clone()) {
            return Err("device flow polling already running".to_string());
        }
    }
    struct PollGuard {
        code: String,
    }
    impl Drop for PollGuard {
        fn drop(&mut self) {
            if let Ok(mut active) = active_polls_slot().lock() {
                active.remove(&self.code);
            }
        }
    }
    let _poll_guard = PollGuard {
        code: device_code.clone(),
    };

    println!(
        "[github_device_flow_poll] client_id_len={} interval={} timeout={}",
        client_id.len(),
        interval,
        timeout
    );
    let client = github_client()?;
    let start = Instant::now();
    let mut wait = Duration::from_secs(interval.max(1));

    loop {
        if start.elapsed() > Duration::from_secs(timeout) {
            return Err("device flow timeout".to_string());
        }

        println!("[github_device_flow_poll] POST {}", ACCESS_TOKEN_URL);
        let resp = match client
            .post(ACCESS_TOKEN_URL)
            .header("Accept", "application/json")
            .form(&[
                ("client_id", client_id.clone()),
                ("device_code", device_code.clone()),
                (
                    "grant_type",
                    "urn:ietf:params:oauth:grant-type:device_code".to_string(),
                ),
            ])
            .send()
            .await
        {
            Ok(resp) => resp,
            Err(err) => {
                let detail = format_reqwest_error(err);
                println!(
                    "[github_device_flow_poll] send failed, retry after {:?}, detail={}",
                    wait, detail
                );
                tokio::time::sleep(wait).await;
                continue;
            }
        };

        let status = resp.status();
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();

        println!(
            "[github_device_flow_poll] status={} content-type={}",
            status.as_u16(),
            content_type
        );

        if !status.is_success() || !content_type.contains("application/json") {
            let body = resp.text().await.unwrap_or_default();
            let snippet: String = body.chars().take(800).collect();
            println!(
                "[github_device_flow_poll] error-body-snippet={}",
                snippet
            );
            return Err(format!(
                "device flow poll failed: status={} content-type={} body={}",
                status.as_u16(),
                content_type,
                snippet
            ));
        }

        let payload = resp
            .json::<DeviceFlowPollResponse>()
            .await
            .map_err(|e| e.to_string())?;

        if let Some(token) = payload.access_token {
            println!("[github_device_flow_poll] ok token_len={}", token.len());
            set_session_token(token.clone());
            persist_token_best_effort(&token);
            mark_login_expiry_best_effort(&app);
            return Ok(token);
        }

        match payload.error.as_deref() {
            Some("authorization_pending") => {
                println!("[github_device_flow_poll] pending, wait={:?}", wait);
                tokio::time::sleep(wait).await;
            }
            Some("slow_down") => {
                let next = payload.interval.unwrap_or(interval).max(1) + 5;
                wait = Duration::from_secs(next);
                println!("[github_device_flow_poll] slow_down, wait={:?}", wait);
                tokio::time::sleep(wait).await;
            }
            Some("expired_token") => return Err("device flow expired".to_string()),
            Some("access_denied") => return Err("device flow denied".to_string()),
            Some(other) => {
                let detail = payload.error_description.unwrap_or_default();
                return Err(format!("device flow error: {other} {detail}"));
            }
            None => tokio::time::sleep(wait).await,
        }
    }
}

#[tauri::command]
pub async fn github_token_is_valid(app: AppHandle) -> AnyResult<bool> {
    let token = match read_token(&app) {
        Ok(token) => token,
        Err(_) => return Ok(false),
    };

    let client = github_client()?;
    let resp = client
        .get(format!("{API_BASE}/user"))
        .header("Accept", "application/vnd.github+json")
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if resp.status().is_success() {
        Ok(true)
    } else if resp.status().as_u16() == 401 {
        Ok(false)
    } else {
        let body = resp.text().await.unwrap_or_default();
        Err(format!("token check failed: {}", body))
    }
}

#[tauri::command]
pub async fn github_get_current_user(app: AppHandle) -> AnyResult<GithubUser> {
    let token = read_token(&app)?;
    let client = github_client()?;
    user_from_token(&client, &token).await
}

#[tauri::command]
pub async fn github_get_user_with_token(token: String) -> AnyResult<GithubUser> {
    let client = github_client()?;
    user_from_token(&client, &token).await
}

#[tauri::command]
pub fn github_open_in_browser(url: String) -> AnyResult<()> {
    #[cfg(target_os = "linux")]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(&url);
        c
    };

    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(&url);
        c
    };

    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", "", &url]);
        c
    };

    let status = cmd.status().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("open browser failed with status: {}", status))
    }
}

#[tauri::command]
pub async fn github_logout(app: AppHandle) -> AnyResult<()> {
    clear_session_token();
    clear_login_expiry_best_effort(&app);
    crate::keyring_store::delete_github_token()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn github_set_token(token: String, app: AppHandle) -> AnyResult<()> {
    let token = sanitize_token_input(token)
        .ok_or_else(|| "token cannot be empty".to_string())?;
    set_session_token(token.clone());
    persist_token_best_effort(&token);
    mark_login_expiry_best_effort(&app);
    Ok(())
}

#[tauri::command]
pub async fn github_create_repo(
    name: String,
    description: Option<String>,
    private: Option<bool>,
    auto_init: Option<bool>,
    token: Option<String>,
    app: AppHandle,
) -> AnyResult<RepoInfo> {
    let token = resolve_token_input(token, &app)?;
    let client = github_client()?;
    let payload = CreateRepoRequest {
        name,
        description,
        private,
        auto_init,
    };

    let resp = client
        .post(format!("{API_BASE}/user/repos"))
        .header("Accept", "application/vnd.github+json")
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("create repo failed: {}", body));
    }

    resp.json::<RepoInfo>().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn github_clone_repo(
    clone_url: String,
    local_path: String,
    token: Option<String>,
    app: AppHandle,
) -> AnyResult<()> {
    let token = resolve_token_input(token, &app)?;

    std::fs::create_dir_all(&local_path).map_err(|e| e.to_string())?;

    let mut callbacks = git2::RemoteCallbacks::new();
    callbacks.credentials(move |_url, _username, _allowed| {
        git2::Cred::userpass_plaintext("x-access-token", &token)
    });

    let mut fetch_options = git2::FetchOptions::new();
    fetch_options.remote_callbacks(callbacks);

    let mut builder = git2::build::RepoBuilder::new();
    builder.fetch_options(fetch_options);
    builder
        .clone(&clone_url, std::path::Path::new(&local_path))
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_token_input_trims_and_rejects_empty() {
        assert_eq!(sanitize_token_input("  abc  ".to_string()).as_deref(), Some("abc"));
        assert!(sanitize_token_input("   ".to_string()).is_none());
        assert!(sanitize_token_input("".to_string()).is_none());
    }
}
