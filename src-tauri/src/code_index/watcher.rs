use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use notify::RecommendedWatcher;
use notify_debouncer_mini::notify::RecursiveMode;
use notify_debouncer_mini::notify::{Config as NotifyConfig, EventKindMask};
use notify_debouncer_mini::{new_debouncer_opt, Config, DebounceEventResult, DebouncedEventBatch, Debouncer};

use super::indexer::{index_paths, index_project};
use super::language::IndexError;
use super::store::{IndexStats, Store};

/// Keeps watching a project folder; dropping it stops the watch.
pub struct ProjectWatcher {
    _debouncer: Debouncer<RecommendedWatcher>,
}

/// Watches `root` and, after changes settle (300 ms), updates the index in `db_path`.
/// `on_update` receives the new counts (or the error) after each batch.
pub fn watch_project(
    root: PathBuf,
    db_path: PathBuf,
    on_update: Arc<dyn Fn(Result<IndexStats, IndexError>) + Send + Sync>,
) -> Result<ProjectWatcher, IndexError> {
    // Events carry canonical paths (on macOS /var is really /private/var), so watch the canonical root.
    let root = root.canonicalize()?;
    let handler_root = root.clone();
    // A recursive watch follows symlinked folders by default (inotify on Linux): a link to `/` would
    // watch the whole disk. index_paths also drops paths through links, in case a backend ignores this.
    let config = Config::default()
        .with_timeout(Duration::from_millis(300))
        .with_notify_config(NotifyConfig::default().with_event_kinds(EventKindMask::CORE).with_follow_symlinks(false));
    let mut debouncer = new_debouncer_opt(config, move |result: DebounceEventResult| {
        let outcome = (|| -> Result<IndexStats, IndexError> {
            // a short-lived connection per batch; the writer for a full run is a different one
            let mut store = Store::connect(&db_path)?;
            match result {
                Ok(DebouncedEventBatch::Events(events)) => {
                    let paths: Vec<PathBuf> = events.into_iter().map(|e| e.path).collect();
                    index_paths(&handler_root, &mut store, &paths)?;
                }
                // events were missed: look at everything again
                Ok(DebouncedEventBatch::Rescan) => {
                    index_project(&handler_root, &mut store, &AtomicBool::new(false), &mut |_| {})?;
                }
                Ok(_) => {}
                Err(e) => return Err(IndexError::Io(e.to_string())),
            }
            store.stats()
        })();
        on_update(outcome);
    })
    .map_err(|e| IndexError::Io(e.to_string()))?;
    debouncer.watcher().watch(&root, RecursiveMode::Recursive).map_err(|e| IndexError::Io(e.to_string()))?;
    Ok(ProjectWatcher { _debouncer: debouncer })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_index::indexer::index_project;
    use crate::code_index::store::Store;
    use std::fs;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    fn wait_for(mut cond: impl FnMut() -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end {
            if cond() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    #[test]
    fn a_new_changed_and_deleted_file_are_picked_up_without_a_full_run() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let root = p.path().canonicalize().unwrap();
        fs::write(root.join("a.ts"), "export function a() {}\n").unwrap();
        let db = d.path().join("i.sqlite");
        let mut s = Store::open(&db).unwrap();
        index_project(&root, &mut s, &AtomicBool::new(false), &mut |_| {}).unwrap();
        drop(s);

        let _w = watch_project(root.clone(), db.clone(), Arc::new(|_| {})).unwrap();
        std::thread::sleep(Duration::from_millis(500)); // let the watch settle
        fs::write(root.join("b.ts"), "export function b() {}\n").unwrap();
        let stats = || Store::open(&db).unwrap().stats().unwrap();
        assert!(wait_for(|| stats().files == 2), "new file indexed");

        fs::write(root.join("a.ts"), "export function a() {}\nexport function a2() {}\n").unwrap();
        assert!(wait_for(|| stats().symbols == 3), "changed file re-parsed");

        fs::remove_file(root.join("b.ts")).unwrap();
        assert!(wait_for(|| stats().files == 1), "deleted file forgotten");
    }
}
