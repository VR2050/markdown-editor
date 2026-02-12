use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct Trie {
    nodes: Vec<TrieNode>,
}

#[derive(Debug, Clone)]
struct TrieNode {
    children: HashMap<char, usize>,
    is_end: bool,
}

impl Trie {
    pub fn new() -> Self {
        Self {
            nodes: vec![TrieNode {
                children: HashMap::new(),
                is_end: false,
            }],
        }
    }

    pub fn insert(&mut self, word: &str) {
        let mut idx = 0usize;
        for ch in word.chars() {
            let next = if let Some(&n) = self.nodes[idx].children.get(&ch) {
                n
            } else {
                let n = self.nodes.len();
                self.nodes.push(TrieNode {
                    children: HashMap::new(),
                    is_end: false,
                });
                self.nodes[idx].children.insert(ch, n);
                n
            };
            idx = next;
        }
        self.nodes[idx].is_end = true;
    }

    pub fn suggest(&self, prefix: &str, limit: usize) -> Vec<String> {
        let mut idx = 0usize;
        for ch in prefix.chars() {
            match self.nodes[idx].children.get(&ch) {
                Some(&n) => idx = n,
                None => return Vec::new(),
            }
        }
        let mut out = Vec::new();
        let mut buffer = prefix.to_string();
        self.collect(idx, &mut buffer, &mut out, limit);
        out
    }

    fn collect(&self, idx: usize, buffer: &mut String, out: &mut Vec<String>, limit: usize) {
        if out.len() >= limit {
            return;
        }
        if self.nodes[idx].is_end {
            out.push(buffer.clone());
            if out.len() >= limit {
                return;
            }
        }
        for (ch, &next) in self.nodes[idx].children.iter() {
            buffer.push(*ch);
            self.collect(next, buffer, out, limit);
            buffer.pop();
            if out.len() >= limit {
                return;
            }
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CompletionItem {
    pub label: String,
    pub kind: String,
}

#[derive(Clone)]
struct CachedTrie {
    trie: Arc<Trie>,
    built_at: Instant,
}

static COMPLETION_CACHE: OnceLock<Mutex<HashMap<PathBuf, CachedTrie>>> = OnceLock::new();
const COMPLETION_CACHE_TTL: Duration = Duration::from_secs(10);

fn cache_store() -> &'static Mutex<HashMap<PathBuf, CachedTrie>> {
    COMPLETION_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn is_ignored_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|s| s.to_str())
        .map(|name| matches!(name, ".git" | "node_modules" | "target" | "dist"))
        .unwrap_or(false)
}

fn is_markdown_like(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|ext| matches!(ext, "md" | "markdown" | "mdx" | "txt"))
        .unwrap_or(false)
}

pub fn collect_wikilinks(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_ignored_dir(e.path()))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| is_markdown_like(e.path()))
    {
        if let Some(name) = entry.path().file_stem().and_then(|s| s.to_str()) {
            out.push(name.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn markdown_keywords() -> Vec<String> {
    vec![
        "# ".to_string(),
        "## ".to_string(),
        "### ".to_string(),
        "- ".to_string(),
        "- [ ] ".to_string(),
        "```\n\n```".to_string(),
        "| Header | Header |\n| --- | --- |\n| Cell | Cell |".to_string(),
    ]
}

pub fn build_trie(root: &Path) -> Trie {
    let mut trie = Trie::new();
    for item in collect_wikilinks(root).into_iter().chain(markdown_keywords()) {
        trie.insert(&item);
    }
    trie
}

fn build_trie_cached(root: &Path) -> Arc<Trie> {
    let key = root.to_path_buf();
    if let Ok(guard) = cache_store().lock() {
        if let Some(hit) = guard.get(&key) {
            if hit.built_at.elapsed() < COMPLETION_CACHE_TTL {
                return Arc::clone(&hit.trie);
            }
        }
    }

    let trie = Arc::new(build_trie(root));
    if let Ok(mut guard) = cache_store().lock() {
        guard.insert(
            key,
            CachedTrie {
                trie: Arc::clone(&trie),
                built_at: Instant::now(),
            },
        );
    }
    trie
}

pub fn search_completions(root: &Path, prefix: &str, limit: usize) -> Vec<CompletionItem> {
    let trie = build_trie_cached(root);
    trie.suggest(prefix, limit)
        .into_iter()
        .map(|label| CompletionItem {
            label,
            kind: "text".to_string(),
        })
        .collect()
}
