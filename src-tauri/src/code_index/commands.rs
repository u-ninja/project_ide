use std::path::Path;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State};

use super::state::{Emit, IndexController, IndexStatus};
use super::store::db_path_for;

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
