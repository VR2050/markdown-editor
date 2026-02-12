use git2::{
    Cred, Direction, FetchOptions, IndexAddOption, MergeOptions, RemoteCallbacks, Repository,
    ResetType, Status, StatusOptions,
};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::time::Duration;
use tokio::sync::{mpsc, Mutex};
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Copy)]
pub enum ConflictStrategy {
    Ours,
    Theirs,
}

impl ConflictStrategy {
    pub fn from_str(input: Option<&str>) -> Self {
        match input.unwrap_or("theirs").to_lowercase().as_str() {
            "ours" => Self::Ours,
            _ => Self::Theirs,
        }
    }
}

pub struct SyncState {
    task: Mutex<Option<JoinHandle<()>>>,
}

impl SyncState {
    pub fn new() -> Self {
        Self {
            task: Mutex::new(None),
        }
    }

    pub async fn start(
        &self,
        repo_path: String,
        strategy: ConflictStrategy,
        token: String,
    ) -> Result<(), String> {
        let mut guard = self.task.lock().await;
        if guard.is_some() {
            return Err("auto-sync already running".to_string());
        }

        let handle = tokio::spawn(async move {
            if let Err(err) = run_auto_sync(repo_path, strategy, token).await {
                eprintln!("auto-sync error: {err}");
            }
        });
        *guard = Some(handle);
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let mut guard = self.task.lock().await;
        if let Some(handle) = guard.take() {
            handle.abort();
        }
        Ok(())
    }
}

pub async fn run_auto_sync(
    repo_path: String,
    strategy: ConflictStrategy,
    token: String,
) -> Result<(), String> {
    let (tx, mut rx) = mpsc::channel::<Event>(128);
    let watcher_tx = tx.clone();

    let mut watcher: RecommendedWatcher = notify::recommended_watcher(move |res| {
        if let Ok(event) = res {
            let _ = watcher_tx.blocking_send(event);
        }
    })
    .map_err(|e| e.to_string())?;

    watcher
        .watch(Path::new(&repo_path), RecursiveMode::Recursive)
        .map_err(|e| e.to_string())?;

    loop {
        let Some(event) = rx.recv().await else { break };
        if !is_event_relevant(&event) {
            continue;
        }

        // Debounce: wait for 5s of silence
        loop {
            let delay = tokio::time::sleep(Duration::from_secs(5));
            tokio::pin!(delay);
            tokio::select! {
                _ = &mut delay => break,
                Some(next_event) = rx.recv() => {
                    if is_event_relevant(&next_event) {
                        continue;
                    }
                },
            }
        }

        if let Err(err) = sync_to_github(&repo_path, &token, strategy) {
            eprintln!("sync_to_github failed: {err}");
        }
    }

    Ok(())
}

fn is_event_relevant(event: &Event) -> bool {
    event.paths.iter().any(|p| !path_is_under_git_dir(p))
}

fn path_is_under_git_dir(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().to_str().map(|s| s == ".git").unwrap_or(false))
}

pub fn sync_to_github(repo_path: &str, token: &str, strategy: ConflictStrategy) -> Result<(), String> {
    let repo = Repository::open(repo_path).map_err(|e| e.to_string())?;
    let branch = current_branch_name(&repo)?;

    stage_all_and_commit(&repo)?;
    fetch_and_merge(&repo, token, strategy, &branch)?;
    push_origin_branch(&repo, token, &branch)?;

    Ok(())
}

fn current_branch_name(repo: &Repository) -> Result<String, String> {
    let head = repo.head().map_err(|e| e.to_string())?;
    if !head.is_branch() {
        return Err("HEAD is detached; please checkout a branch before syncing".to_string());
    }
    head.shorthand()
        .map(|s| s.to_string())
        .ok_or_else(|| "unable to determine current branch name".to_string())
}

fn stage_all_and_commit(repo: &Repository) -> Result<(), String> {
    let mut index = repo.index().map_err(|e| e.to_string())?;
    index
        .add_all(["*"].iter(), IndexAddOption::DEFAULT, None)
        .map_err(|e| e.to_string())?;

    // Stage deletions explicitly for git2 versions without IndexAddOption::REMOVE.
    let mut status_opts = StatusOptions::new();
    status_opts
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);
    let statuses = repo.statuses(Some(&mut status_opts)).map_err(|e| e.to_string())?;
    for entry in statuses.iter() {
        let status = entry.status();
        if status.contains(Status::WT_DELETED) {
            if let Some(path) = entry.path() {
                let _ = index.remove_path(std::path::Path::new(path));
            }
        }
    }

    index.write().map_err(|e| e.to_string())?;

    let tree_id = index.write_tree().map_err(|e| e.to_string())?;

    let signature = repo
        .signature()
        .or_else(|_| git2::Signature::now("Markdown Editor", "editor@local"))
        .map_err(|e| e.to_string())?;

    let parent_commit = repo.head().ok().and_then(|h| h.target())
        .and_then(|oid| repo.find_commit(oid).ok());

    // Avoid empty commits when there is no content change.
    if let Some(ref parent) = parent_commit {
        let parent_tree = parent.tree().map_err(|e| e.to_string())?;
        if parent_tree.id() == tree_id {
            return Ok(());
        }
    } else if index.is_empty() {
        return Ok(());
    }

    let tree = repo.find_tree(tree_id).map_err(|e| e.to_string())?;

    let message = "auto-save";
    match parent_commit {
        Some(parent) => {
            repo.commit(
                Some("HEAD"),
                &signature,
                &signature,
                message,
                &tree,
                &[&parent],
            )
            .map_err(|e| e.to_string())?;
        }
        None => {
            repo.commit(
                Some("HEAD"),
                &signature,
                &signature,
                message,
                &tree,
                &[],
            )
            .map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

fn fetch_and_merge(
    repo: &Repository,
    token: &str,
    strategy: ConflictStrategy,
    branch: &str,
) -> Result<(), String> {
    let mut callbacks = RemoteCallbacks::new();
    callbacks.credentials(move |_url, _username, _allowed| {
        Cred::userpass_plaintext("x-access-token", token)
    });

    let mut fetch_options = FetchOptions::new();
    fetch_options.remote_callbacks(callbacks);

    let mut remote = repo.find_remote("origin").map_err(|e| e.to_string())?;
    remote.connect(Direction::Fetch).map_err(|e| e.to_string())?;
    let refspec = format!("refs/heads/{branch}");
    remote
        .fetch(&[&refspec], Some(&mut fetch_options), None)
        .map_err(|e| e.to_string())?;

    let fetch_head = repo.find_reference("FETCH_HEAD").map_err(|e| e.to_string())?;
    let fetch_commit = repo
        .reference_to_annotated_commit(&fetch_head)
        .map_err(|e| e.to_string())?;

    let (analysis, _) = repo
        .merge_analysis(&[&fetch_commit])
        .map_err(|e| e.to_string())?;

    if analysis.is_up_to_date() {
        return Ok(());
    }

    if analysis.is_fast_forward() {
        let refname = format!("refs/heads/{branch}");
        let mut reference = repo.find_reference(&refname).map_err(|_| {
            format!("local branch `{branch}` not found, create it by checking out a branch")
        })?;
        reference
            .set_target(fetch_commit.id(), "fast-forward")
            .map_err(|e| e.to_string())?;
        repo.set_head(&refname).map_err(|e| e.to_string())?;
        repo.checkout_head(None).map_err(|e| e.to_string())?;
        return Ok(());
    }

    if analysis.is_normal() {
        let mut merge_opts = MergeOptions::new();
        match strategy {
            ConflictStrategy::Ours => {
                merge_opts.file_favor(git2::FileFavor::Ours);
            }
            ConflictStrategy::Theirs => {
                merge_opts.file_favor(git2::FileFavor::Theirs);
            }
        }

        repo.merge(&[&fetch_commit], Some(&mut merge_opts), None)
            .map_err(|e| e.to_string())?;

        let mut index = repo.index().map_err(|e| e.to_string())?;
        if index.has_conflicts() {
            // Simple conflict strategy: reset hard to ours/theirs to avoid crashing
            let target = match strategy {
                ConflictStrategy::Ours => repo.head().map_err(|e| e.to_string())?.target(),
                ConflictStrategy::Theirs => Some(fetch_commit.id()),
            }
            .ok_or_else(|| "missing target for conflict resolution".to_string())?;

            let obj = repo.find_object(target, None).map_err(|e| e.to_string())?;
            repo.reset(&obj, ResetType::Hard, None)
                .map_err(|e| e.to_string())?;

            repo.cleanup_state().map_err(|e| e.to_string())?;
            return Ok(());
        }

        // If merge succeeded without conflicts, create merge commit
        let tree_id = index.write_tree().map_err(|e| e.to_string())?;
        let tree = repo.find_tree(tree_id).map_err(|e| e.to_string())?;
        let signature = repo
            .signature()
            .or_else(|_| git2::Signature::now("Markdown Editor", "editor@local"))
            .map_err(|e| e.to_string())?;

        let head_commit = repo.head().map_err(|e| e.to_string())?;
        let head_commit = repo
            .find_commit(head_commit.target().ok_or("invalid HEAD")?)
            .map_err(|e| e.to_string())?;
        let merge_commit = repo
            .find_commit(fetch_commit.id())
            .map_err(|e| e.to_string())?;

        repo.commit(
            Some("HEAD"),
            &signature,
            &signature,
            "merge remote",
            &tree,
            &[&head_commit, &merge_commit],
        )
        .map_err(|e| e.to_string())?;

        repo.checkout_head(None).map_err(|e| e.to_string())?;
        repo.cleanup_state().map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn push_origin_branch(repo: &Repository, token: &str, branch: &str) -> Result<(), String> {
    let mut callbacks = RemoteCallbacks::new();
    callbacks.credentials(move |_url, _username, _allowed| {
        Cred::userpass_plaintext("x-access-token", token)
    });

    let mut push_options = git2::PushOptions::new();
    push_options.remote_callbacks(callbacks);

    let mut remote = repo.find_remote("origin").map_err(|e| e.to_string())?;
    let refspec = format!("refs/heads/{branch}:refs/heads/{branch}");
    remote
        .push(&[&refspec], Some(&mut push_options))
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_git_internal_paths() {
        assert!(path_is_under_git_dir(Path::new("/repo/.git/index")));
        assert!(path_is_under_git_dir(Path::new(".git/objects/ab/cd")));
        assert!(!path_is_under_git_dir(Path::new("/repo/docs/readme.md")));
    }
}
