use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use serde::Serialize;

use super::indexer::index_project;
use super::language::IndexError;
use super::store::{IndexStats, Store};
use super::watcher::{watch_project, ProjectWatcher};

/// What the UI shows about indexing. `state` is "idle", "indexing", "ready" or "disabled".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub state: String,
    pub root: Option<String>,
    pub done: usize,
    pub total: usize,
    pub files: usize,
    pub symbols: usize,
    pub message: Option<String>,
}

impl IndexStatus {
    pub fn idle() -> IndexStatus {
        IndexStatus { state: "idle".into(), root: None, done: 0, total: 0, files: 0, symbols: 0, message: None }
    }
    fn indexing(root: &str, done: usize, total: usize) -> IndexStatus {
        IndexStatus { state: "indexing".into(), root: Some(root.into()), done, total, files: 0, symbols: 0, message: None }
    }
    fn ready(root: &str, stats: IndexStats) -> IndexStatus {
        IndexStatus {
            state: "ready".into(),
            root: Some(root.into()),
            done: stats.files,
            total: stats.files,
            files: stats.files,
            symbols: stats.symbols,
            message: None,
        }
    }
    pub fn disabled(root: &str, message: String) -> IndexStatus {
        IndexStatus { state: "disabled".into(), root: Some(root.into()), done: 0, total: 0, files: 0, symbols: 0, message: Some(message) }
    }
}

pub type Emit = Arc<dyn Fn(&IndexStatus) + Send + Sync>;

struct Inner {
    status: IndexStatus,
    cancel: Option<Arc<AtomicBool>>,
    watcher: Option<ProjectWatcher>,
    threads: Vec<JoinHandle<()>>,
}

/// Owns the background indexing run of the opened project. Starting a new run cancels the old one,
/// and only the newest run may publish a status, so results of two projects never mix.
pub struct IndexController {
    inner: Arc<Mutex<Inner>>,
    /// Bumped on every start/stop; a run publishes only while its own number is current.
    generation: Arc<AtomicU64>,
}

impl Default for IndexController {
    fn default() -> Self {
        IndexController {
            inner: Arc::new(Mutex::new(Inner { status: IndexStatus::idle(), cancel: None, watcher: None, threads: Vec::new() })),
            generation: Arc::new(AtomicU64::new(0)),
        }
    }
}

impl IndexController {
    /// Starts indexing `root` into the database at `db_path` on a background thread, then keeps it
    /// up to date by watching the folder.
    pub fn start(&self, root: PathBuf, db_path: PathBuf, emit: Emit) {
        let root_text = root.to_string_lossy().to_string();
        let cancel = Arc::new(AtomicBool::new(false));
        let run_id;
        {
            // The generation changes and the first status is published under one lock, so a late
            // message from the previous run can never land after it.
            let mut inner = self.inner.lock().unwrap();
            run_id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
            if let Some(old) = inner.cancel.take() {
                old.store(true, Ordering::Relaxed);
            }
            inner.watcher = None;
            inner.cancel = Some(cancel.clone());
            inner.status = IndexStatus::indexing(&root_text, 0, 0);
            emit(&inner.status);
        }

        let inner_arc = self.inner.clone();
        let generation = self.generation.clone();
        let publish: Arc<dyn Fn(IndexStatus) + Send + Sync> = {
            let inner = inner_arc.clone();
            let generation = generation.clone();
            Arc::new(move |status: IndexStatus| {
                let mut inner = inner.lock().unwrap();
                if generation.load(Ordering::SeqCst) == run_id {
                    inner.status = status;
                    emit(&inner.status);
                }
            })
        };

        let handle = std::thread::spawn(move || {
            let outcome = (|| -> Result<IndexStats, IndexError> {
                let mut store = Store::open(&db_path)?;
                let progress_publish = publish.clone();
                let root_for_progress = root_text.clone();
                index_project(&root, &mut store, &cancel, &mut |p| {
                    progress_publish(IndexStatus::indexing(&root_for_progress, p.done, p.total));
                })?;
                store.stats()
            })();
            match outcome {
                Ok(stats) => {
                    publish(IndexStatus::ready(&root_text, stats));
                    // keep the index current; the watcher belongs to this run only.
                    // It starts only now, so files saved during the run above sent no events to
                    // anyone: one more pass after it is up catches them (unchanged files are skipped).
                    let on_update = {
                        let publish = publish.clone();
                        let root_text = root_text.clone();
                        Arc::new(move |r: Result<IndexStats, IndexError>| {
                            if let Ok(stats) = r {
                                publish(IndexStatus::ready(&root_text, stats));
                            }
                        })
                    };
                    if let Ok(watcher) = watch_project(root.clone(), db_path.clone(), on_update) {
                        let mut inner = inner_arc.lock().unwrap();
                        if generation.load(Ordering::SeqCst) != run_id {
                            return; // a newer run took over while the watch was starting
                        }
                        inner.watcher = Some(watcher);
                    }
                    let catch_up = Store::open(&db_path).and_then(|mut store| {
                        let report = index_project(&root, &mut store, &cancel, &mut |_| {})?;
                        Ok((report, store.stats()?))
                    });
                    if let Ok((report, stats)) = catch_up
                        && (report.parsed > 0 || report.removed > 0)
                    {
                        publish(IndexStatus::ready(&root_text, stats));
                    }
                }
                Err(IndexError::Cancelled) => {} // a newer run (or stop) owns the status now
                Err(e) => publish(IndexStatus::disabled(&root_text, e.to_string())),
            }
        });
        let mut inner = self.inner.lock().unwrap();
        // LEARN: `retain` keeps only the handles whose thread is still running; finished ones are dropped.
        inner.threads.retain(|t| !t.is_finished());
        inner.threads.push(handle);
    }

    pub fn status(&self) -> IndexStatus {
        self.inner.lock().unwrap().status.clone()
    }

    /// Marks indexing as unavailable for a project (and stops anything running) with a reason.
    pub fn disable(&self, root: &std::path::Path, message: String, emit: Emit) {
        let mut inner = self.inner.lock().unwrap();
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(c) = inner.cancel.take() {
            c.store(true, Ordering::Relaxed);
        }
        inner.watcher = None;
        inner.status = IndexStatus::disabled(&root.to_string_lossy(), message);
        emit(&inner.status);
    }

    /// Cancels the current run, stops watching and goes back to idle.
    pub fn stop(&self) {
        let mut inner = self.inner.lock().unwrap();
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(c) = inner.cancel.take() {
            c.store(true, Ordering::Relaxed);
        }
        inner.watcher = None;
        inner.status = IndexStatus::idle();
    }

    /// Waits for every started run to finish (tests, and shutting down).
    pub fn wait_idle(&self) {
        let threads = std::mem::take(&mut self.inner.lock().unwrap().threads);
        for t in threads {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_index::store::Store;
    use std::fs;
    use std::sync::Mutex;

    fn project(files: usize) -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        for i in 0..files {
            fs::write(t.path().join(format!("f{i}.ts")), format!("export function f{i}() {{}}\n")).unwrap();
        }
        t
    }
    fn capture() -> (Emit, Arc<Mutex<Vec<IndexStatus>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let l = log.clone();
        (Arc::new(move |s: &IndexStatus| l.lock().unwrap().push(s.clone())), log)
    }

    #[test]
    fn a_run_reaches_ready_with_counts_and_reports_progress() {
        let (p, d) = (project(5), tempfile::tempdir().unwrap());
        let (emit, log) = capture();
        let c = IndexController::default();
        c.start(p.path().to_path_buf(), d.path().join("i.sqlite"), emit);
        c.wait_idle();
        let s = c.status();
        assert_eq!((s.state.as_str(), s.files, s.symbols), ("ready", 5, 5));
        assert!(log.lock().unwrap().iter().any(|e| e.state == "indexing"));
        assert_eq!(log.lock().unwrap().last().unwrap().state, "ready");
    }

    #[test]
    fn starting_a_new_run_cancels_the_previous_one_and_results_never_mix() {
        let (a, b, d) = (project(400), project(3), tempfile::tempdir().unwrap());
        let (emit, log) = capture();
        let c = IndexController::default();
        c.start(a.path().to_path_buf(), d.path().join("a.sqlite"), emit.clone());
        c.start(b.path().to_path_buf(), d.path().join("b.sqlite"), emit);
        c.wait_idle();
        let s = c.status();
        assert_eq!((s.state.as_str(), s.files), ("ready", 3));
        assert_eq!(s.root.as_deref(), Some(b.path().to_str().unwrap()));
        let log = log.lock().unwrap();
        let first_b = log.iter().position(|e| e.root.as_deref() == Some(b.path().to_str().unwrap())).unwrap();
        assert!(log[first_b..].iter().all(|e| e.root.as_deref() == Some(b.path().to_str().unwrap())), "no status of the old project after the new one started");
        // the old project's database is intact
        assert!(Store::open(&d.path().join("a.sqlite")).is_ok());
    }

    #[test]
    fn files_saved_during_the_first_run_are_not_left_stale() {
        // The watcher starts after the first run, so it never sees edits made during it.
        let (p, d) = (project(300), tempfile::tempdir().unwrap());
        let root = p.path().to_path_buf();
        let edited = Arc::new(AtomicBool::new(false));
        let emit: Emit = {
            let (root, edited) = (root.clone(), edited.clone());
            Arc::new(move |s: &IndexStatus| {
                if s.state == "indexing" && s.done >= 100 && !edited.swap(true, Ordering::SeqCst) {
                    for i in 0..300 {
                        fs::write(root.join(format!("f{i}.ts")), format!("export function f{i}() {{}}\nexport function g{i}() {{}}\n")).unwrap();
                    }
                }
            })
        };
        let c = IndexController::default();
        c.start(root, d.path().join("i.sqlite"), emit);
        c.wait_idle();
        assert!(edited.load(Ordering::SeqCst));
        let s = c.status();
        assert_eq!((s.state.as_str(), s.files, s.symbols), ("ready", 300, 600));
    }

    #[test]
    fn an_unusable_database_location_disables_indexing_with_a_message() {
        let (p, d) = (project(2), tempfile::tempdir().unwrap());
        let blocker = d.path().join("blocker");
        fs::write(&blocker, "x").unwrap();
        let (emit, _log) = capture();
        let c = IndexController::default();
        c.start(p.path().to_path_buf(), blocker.join("sub").join("i.sqlite"), emit);
        c.wait_idle();
        let s = c.status();
        assert_eq!(s.state, "disabled");
        assert!(s.message.is_some_and(|m| !m.is_empty()));
    }

    #[test]
    fn stop_cancels_a_run_and_goes_idle() {
        let (p, d) = (project(400), tempfile::tempdir().unwrap());
        let (emit, _log) = capture();
        let c = IndexController::default();
        c.start(p.path().to_path_buf(), d.path().join("i.sqlite"), emit);
        c.stop();
        c.wait_idle();
        assert_eq!(c.status().state, "idle");
    }

    #[test]
    fn a_missing_project_folder_disables_indexing_without_panicking() {
        let d = tempfile::tempdir().unwrap();
        let (emit, _log) = capture();
        let c = IndexController::default();
        c.start(d.path().join("does-not-exist"), d.path().join("i.sqlite"), emit);
        c.wait_idle();
        assert_eq!(c.status().state, "disabled");
    }
}
