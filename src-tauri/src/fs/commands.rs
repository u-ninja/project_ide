use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use tauri::State;

use super::boundary::resolve_in_root;
use super::error::FsError;
use super::state::ProjectState;

pub const MAX_READ_BYTES: u64 = 5 * 1024 * 1024;
// Folders the explorer never lists (huge and rarely useful to read).
const HIDDEN: [&str; 2] = [".git", "node_modules"];

// LEARN: `Metadata::modified()` is a SystemTime; we convert to milliseconds since the Unix
// epoch (like `Date.getTime()`) because that is a plain number the frontend can hold.
fn mtime_ms(meta: &std::fs::Metadata) -> Result<u64, FsError> {
    let since_epoch = meta.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(since_epoch.as_millis() as u64)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub name: String,
    pub root: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub rel_path: String,
    pub is_dir: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileContent {
    pub text: String,
    pub mtime_ms: u64,
}

// ---- plain functions: take the root explicitly so tests need no Tauri state ----

pub fn project_info(path: &Path) -> Result<ProjectInfo, FsError> {
    let root = path.canonicalize()?;
    if !root.is_dir() {
        return Err(FsError::Io("not a folder".into()));
    }
    // LEARN: `file_name()` is an Option (a root like `/` has none); `map`/`unwrap_or_else`
    // chain like `x?.y ?? fallback`. `into_owned` turns the borrowed text into an owned String.
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.to_string_lossy().into_owned());
    Ok(ProjectInfo { name, root: root.to_string_lossy().into_owned() })
}

pub fn list_dir_in(root: &Path, rel: &str) -> Result<Vec<DirEntry>, FsError> {
    let dir = resolve_in_root(root, rel)?;
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if HIDDEN.contains(&name.as_str()) {
            continue;
        }
        // `metadata` follows symlinks (a link to a folder counts as a folder); a dangling
        // link just shows as a file. Opening it still goes through the boundary check.
        let is_dir = std::fs::metadata(entry.path()).map(|m| m.is_dir()).unwrap_or(false);
        let rel_path = Path::new(rel).join(&name).to_string_lossy().into_owned();
        out.push(DirEntry { name, rel_path, is_dir });
    }
    // Folders first, then case-insensitive by name.
    out.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

pub fn read_file_in(root: &Path, rel: &str) -> Result<FileContent, FsError> {
    let path = resolve_in_root(root, rel)?;
    let meta = std::fs::metadata(&path)?;
    if meta.len() > MAX_READ_BYTES {
        return Err(FsError::TooLarge { bytes: meta.len() });
    }
    // LEARN: `String::from_utf8` takes ownership of the bytes and fails if they aren't valid
    // UTF-8 (binary files); `map_err` swaps that error for our own `NotText`.
    let text = String::from_utf8(std::fs::read(&path)?).map_err(|_| FsError::NotText)?;
    Ok(FileContent { text, mtime_ms: mtime_ms(&meta)? })
}

/// Writes `text`. `expected_mtime_ms` is the modified-time the caller saw when it read the
/// file: if the file changed (or vanished) since, nothing is written. `None` means "new file
/// or the user chose to overwrite". Returns the new modified-time.
pub fn write_file_in(root: &Path, rel: &str, text: &str, expected_mtime_ms: Option<u64>) -> Result<u64, FsError> {
    let path = resolve_in_root(root, rel)?;
    // LEARN: matching on a tuple checks two things at once, like nested ifs. The compiler
    // forces every combination to be handled.
    match (std::fs::metadata(&path), expected_mtime_ms) {
        (Ok(meta), Some(expected)) => {
            let current = mtime_ms(&meta)?;
            if current != expected {
                return Err(FsError::Stale { current_mtime_ms: current });
            }
        }
        (Err(e), Some(_)) if e.kind() == std::io::ErrorKind::NotFound => return Err(FsError::NotFound),
        (Err(e), _) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {} // overwrite confirmed, or creating a new file
    }
    // Note: a tiny window exists between the check above and this write; acceptable for a
    // local editor, and much narrower than the minutes a buffer stays open.
    std::fs::write(&path, text)?;
    mtime_ms(&std::fs::metadata(&path)?)
}

// ---- Tauri commands: thin wrappers that fetch the root from state ----

// LEARN: Rust shows the native folder dialog itself and takes NO path from the webview. If this
// command accepted a path, any script running in the UI could call it with "/" and then read
// the whole disk through `read_file`. `AppHandle` is the handle to the running app (like a
// global `app` object); `DialogExt` adds `.dialog()` to it. `blocking_pick_folder` waits for the
// user, which is fine here because async commands run off the UI thread.
// `Ok(None)` (like `null`) means the user cancelled.
#[tauri::command]
pub async fn open_project(
    app: tauri::AppHandle,
    state: State<'_, ProjectState>,
) -> Result<Option<ProjectInfo>, FsError> {
    use tauri_plugin_dialog::DialogExt;
    // LEARN: `let Some(x) = expr else { return ... };` unwraps an Option or exits early.
    let Some(picked) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| FsError::Io(e.to_string()))?;
    let info = project_info(&path)?;
    state.set(Path::new(&info.root).to_path_buf())?;
    // Index the new project in the background (a previous project's run is cancelled).
    crate::code_index::commands::start_for_project(&app, Path::new(&info.root));
    Ok(Some(info))
}

#[tauri::command]
pub async fn list_dir(rel: String, state: State<'_, ProjectState>) -> Result<Vec<DirEntry>, FsError> {
    list_dir_in(&state.root()?, &rel)
}

#[tauri::command]
pub async fn read_file(rel: String, state: State<'_, ProjectState>) -> Result<FileContent, FsError> {
    read_file_in(&state.root()?, &rel)
}

#[tauri::command]
pub async fn write_file(
    rel: String,
    text: String,
    expected_mtime_ms: Option<u64>,
    state: State<'_, ProjectState>,
) -> Result<u64, FsError> {
    write_file_in(&state.root()?, &rel, &text, expected_mtime_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};
    use tempfile::TempDir;

    fn setup() -> (TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("project");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("node_modules/x")).unwrap();
        fs::write(root.join("src/a.txt"), "a").unwrap();
        fs::write(root.join("b.txt"), "b").unwrap();
        fs::write(root.join("A.txt"), "A").unwrap();
        (tmp, root)
    }

    #[test]
    fn list_dir_sorts_folders_first_and_hides_git() {
        let (_t, root) = setup();
        let names: Vec<_> = list_dir_in(&root, "").unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["docs", "src", "A.txt", "b.txt"]);
    }

    #[test]
    fn list_dir_reports_relative_paths_and_kinds() {
        let (_t, root) = setup();
        let entries = list_dir_in(&root, "src").unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].rel_path, "src/a.txt");
        assert!(!entries[0].is_dir);
    }

    #[test]
    fn list_dir_rejects_outside_path() {
        let (_t, root) = setup();
        assert!(matches!(list_dir_in(&root, "..").unwrap_err(), FsError::OutsideProject));
    }

    #[test]
    fn read_file_returns_text_and_mtime() {
        let (_t, root) = setup();
        let f = read_file_in(&root, "src/a.txt").unwrap();
        assert_eq!(f.text, "a");
        assert!(f.mtime_ms > 0);
    }

    #[test]
    fn read_file_rejects_binary() {
        let (_t, root) = setup();
        fs::write(root.join("bin.dat"), [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(read_file_in(&root, "bin.dat").unwrap_err(), FsError::NotText));
    }

    #[test]
    fn read_file_rejects_over_5mb() {
        let (_t, root) = setup();
        fs::write(root.join("big.txt"), vec![b'a'; MAX_READ_BYTES as usize + 1]).unwrap();
        match read_file_in(&root, "big.txt").unwrap_err() {
            FsError::TooLarge { bytes } => assert_eq!(bytes, MAX_READ_BYTES + 1),
            other => panic!("expected TooLarge, got {other:?}"),
        }
    }

    #[test]
    fn write_file_updates_and_returns_new_mtime() {
        let (_t, root) = setup();
        let m1 = read_file_in(&root, "src/a.txt").unwrap().mtime_ms;
        let m2 = write_file_in(&root, "src/a.txt", "new", Some(m1)).unwrap();
        let after = read_file_in(&root, "src/a.txt").unwrap();
        assert_eq!(after.text, "new");
        assert_eq!(after.mtime_ms, m2);
    }

    #[test]
    fn write_file_refuses_when_disk_changed() {
        let (_t, root) = setup();
        let m1 = read_file_in(&root, "src/a.txt").unwrap().mtime_ms;
        // Simulate another program touching the file after we read it.
        let f = fs::OpenOptions::new().write(true).open(root.join("src/a.txt")).unwrap();
        f.set_modified(SystemTime::now() + Duration::from_secs(5)).unwrap();
        let err = write_file_in(&root, "src/a.txt", "mine", Some(m1)).unwrap_err();
        assert!(matches!(err, FsError::Stale { .. }));
        assert_eq!(fs::read_to_string(root.join("src/a.txt")).unwrap(), "a"); // untouched
    }

    #[test]
    fn write_file_overwrites_when_expected_none() {
        let (_t, root) = setup();
        write_file_in(&root, "src/a.txt", "forced", None).unwrap();
        assert_eq!(fs::read_to_string(root.join("src/a.txt")).unwrap(), "forced");
    }

    #[test]
    fn write_file_creates_a_new_file_when_expected_none() {
        let (_t, root) = setup();
        write_file_in(&root, "src/new.txt", "hi", None).unwrap();
        assert_eq!(fs::read_to_string(root.join("src/new.txt")).unwrap(), "hi");
    }

    #[test]
    fn write_file_refuses_when_file_was_deleted() {
        let (_t, root) = setup();
        let m1 = read_file_in(&root, "src/a.txt").unwrap().mtime_ms;
        fs::remove_file(root.join("src/a.txt")).unwrap();
        let err = write_file_in(&root, "src/a.txt", "mine", Some(m1)).unwrap_err();
        assert!(matches!(err, FsError::NotFound));
        assert!(!root.join("src/a.txt").exists()); // not silently recreated
    }

    #[test]
    fn write_file_rejects_outside_path() {
        let (_t, root) = setup();
        let err = write_file_in(&root, "../evil.txt", "x", None).unwrap_err();
        assert!(matches!(err, FsError::OutsideProject));
    }

    #[test]
    fn commands_error_without_open_project() {
        let state = ProjectState::default();
        assert!(matches!(state.root().unwrap_err(), FsError::NoProject));
    }

    #[test]
    fn project_info_names_the_folder_and_rejects_files() {
        let (_t, root) = setup();
        let info = project_info(&root).unwrap();
        assert_eq!(info.name, "project");
        assert!(project_info(&root.join("b.txt")).is_err());
    }

    #[test]
    fn state_remembers_the_opened_root() {
        let (_t, root) = setup();
        let state = ProjectState::default();
        state.set(root.clone()).unwrap();
        assert_eq!(state.root().unwrap(), root);
    }
}
