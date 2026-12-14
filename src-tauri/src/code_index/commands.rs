use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::fs::state::ProjectState;

use super::search::{self, SearchResults, SymbolHit, TextMatch, TextOptions};
use super::usages::{self, SymbolUsage};
use super::state::{Emit, IndexController, IndexStatus};
use super::store::{db_path_for, Store};

/// Most results a search returns; the UI shows "showing the first N" beyond that.
const SEARCH_LIMIT: usize = 500;

/// Number of the newest text search (see `search_text`).
// LEARN: a `static` atomic is one shared counter for the whole app, safe to change from any thread.
static TEXT_SEARCH: AtomicU64 = AtomicU64::new(0);

/// Where indexing stands for the opened project (idle, indexing with progress, ready, disabled).
#[tauri::command]
pub fn index_status(controller: State<'_, IndexController>) -> IndexStatus {
    controller.status()
}

/// Called right after a project is opened: indexes it in the background and keeps it current.
/// Progress is pushed to the UI as `index://progress` events.
pub fn start_for_project(app: &AppHandle, root: &Path) {
    let controller = app.state::<IndexController>();
    let emitter = app.clone();
    // LEARN: `move` makes the closure own `emitter` so it can outlive this function (the indexing
    // thread keeps calling it). `let _ =` deliberately ignores a failed emit (the window is gone).
    let emit: Emit = Arc::new(move |status| {
        let _ = emitter.emit("index://progress", status);
    });
    match app.path().app_data_dir() {
        Ok(dir) => controller.start(root.to_path_buf(), db_path_for(&dir, root), emit),
        Err(e) => controller.disable(root, format!("no app data folder for the index: {e}"), emit),
    }
}

/// Text search over the opened project (literal by default, regex on request).
#[tauri::command]
pub async fn search_text(
    query: String,
    opts: TextOptions,
    project: State<'_, ProjectState>,
) -> Result<SearchResults<TextMatch>, String> {
    let root = project.root().map_err(|e| e.to_string())?;
    // Each search takes a number; an older one still walking files stops when a newer one starts
    // (the UI already ignores its answer). The error it returns is never shown.
    let mine = TEXT_SEARCH.fetch_add(1, Ordering::SeqCst) + 1;
    // LEARN: searching reads many files, so it runs on a blocking worker thread instead of the
    // async runtime's threads. The nested `?`s unwrap "the thread failed" and then "the search failed".
    tauri::async_runtime::spawn_blocking(move || {
        let is_current = || TEXT_SEARCH.load(Ordering::SeqCst) == mine;
        search::search_text_while(&root, &query, &opts, SEARCH_LIMIT, &is_current)
    })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Symbol-name search in the index (partial results while the index is still being built).
#[tauri::command]
pub async fn search_symbols(
    query: String,
    project: State<'_, ProjectState>,
    app: AppHandle,
) -> Result<SearchResults<SymbolHit>, String> {
    let root = project.root().map_err(|e| e.to_string())?;
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        // Read-only: a query never creates or rebuilds the index the indexer may be writing.
        let Some(store) = Store::open_for_query(&db_path_for(&data_dir, &root))? else {
            return Ok(SearchResults { items: Vec::new(), truncated: false }); // nothing indexed yet
        };
        search::search_symbols(&store, &query, SEARCH_LIMIT)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// Who uses the symbols declared in a line range of a file (from the persisted index).
#[tauri::command]
pub async fn symbol_usages(
    rel_path: String,
    start_line: u32,
    end_line: u32,
    project: State<'_, ProjectState>,
    app: AppHandle,
) -> Result<Vec<SymbolUsage>, String> {
    let root = project.root().map_err(|e| e.to_string())?;
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(store) = Store::open_for_query(&db_path_for(&data_dir, &root))? else { return Ok(Vec::new()) };
        usages::usages_for_range(&store, &rel_path, start_line, end_line)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
