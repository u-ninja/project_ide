use std::path::PathBuf;
use std::sync::Mutex;

use super::error::FsError;

// LEARN: Tauri keeps one shared instance of this struct and hands it to every command.
// Commands can run on different threads at once, so the value sits behind a `Mutex`
// (a lock: `lock()` gives exclusive access until the guard goes out of scope).
// `Option<PathBuf>` is "a path or nothing" (like `string | null`): None = no project open.
// `#[derive(Default)]` gives `ProjectState::default()` with the Mutex holding None.
#[derive(Default)]
pub struct ProjectState(pub Mutex<Option<PathBuf>>);

impl ProjectState {
    pub fn set(&self, root: PathBuf) -> Result<(), FsError> {
        // LEARN: `lock()` returns a Result: Err means another thread panicked while holding
        // the lock ("poisoned"). `*guard = x` writes through the guard into the Option.
        *self.0.lock().map_err(poisoned)? = Some(root);
        Ok(())
    }

    /// The opened project's root, or `NoProject`.
    pub fn root(&self) -> Result<PathBuf, FsError> {
        // LEARN: `.clone()` copies the path out so the lock is released right away; `ok_or`
        // turns `None` into an error, like `x ?? throw new Error()`.
        self.0.lock().map_err(poisoned)?.clone().ok_or(FsError::NoProject)
    }
}

fn poisoned<T>(_: T) -> FsError {
    FsError::Io("project state lock poisoned".into())
}
