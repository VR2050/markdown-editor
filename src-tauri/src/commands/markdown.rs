use pulldown_cmark::{html, Options, Parser};
use std::sync::{Mutex, OnceLock};

static PARSE_CACHE: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();

fn parse_cache() -> &'static Mutex<Option<(String, String)>> {
    PARSE_CACHE.get_or_init(|| Mutex::new(None))
}

#[tauri::command]
pub fn parse_markdown(input: String) -> String {
    if let Ok(guard) = parse_cache().lock() {
        if let Some((cached_in, cached_out)) = &*guard {
            if cached_in == &input {
                return cached_out.clone();
            }
        }
    }

    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_SMART_PUNCTUATION);

    let parser = Parser::new_ext(&input, options);
    let mut output = String::new();
    html::push_html(&mut output, parser);

    // Keep only one recent parse to avoid unbounded memory growth.
    if input.len() <= 200_000 {
        if let Ok(mut guard) = parse_cache().lock() {
            *guard = Some((input, output.clone()));
        }
    }

    output
}
