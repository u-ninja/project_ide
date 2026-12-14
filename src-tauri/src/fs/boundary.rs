use std::path::{Component, Path, PathBuf};

use super::error::FsError;

// LEARN: `&Path` is a borrowed read-only view of a path (like passing a string you won't
// mutate); `PathBuf` is the owned, growable version we return (like a new string).
// `&str` for `rel` because it comes from the frontend as plain text.
//
// LEARN: `Result<T, E>` is Rust's "returns a value or an error" (no exceptions). `?` after
// a call means "if this is Err, return it from this function now" (like auto-rethrow).
/// Turns a project-relative path into a real absolute path, refusing anything that
/// escapes `root` through `..`, absolute paths or symlinks. Works for files that don't exist
/// yet (new files) by checking their parent folder instead.
pub fn resolve_in_root(root: &Path, rel: &str) -> Result<PathBuf, FsError> {
    // canonicalize = resolve symlinks and `..` against the real filesystem.
    let root = root.canonicalize()?;
    let rel_path = Path::new(rel);
    // A root or drive prefix would make `join` replace `root` entirely; refuse it up front.
    if rel_path.components().any(|c| matches!(c, Component::Prefix(_) | Component::RootDir)) {
        return Err(FsError::OutsideProject);
    }
    let joined = root.join(rel_path);

    match joined.canonicalize() {
        Ok(real) => ensure_inside(&root, real),
        // LEARN: `Err(e) if cond` is a match arm with a guard, like `case X if (...)`.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // A symlink whose target is missing also lands here. Writing through it would
            // create a file wherever it points, so treat any existing link as outside.
            if std::fs::symlink_metadata(&joined).is_ok() {
                return Err(FsError::OutsideProject);
            }
            // New file: its parent folder must exist and be inside the project.
            let parent = joined.parent().ok_or(FsError::NotFound)?;
            let name = joined.file_name().ok_or(FsError::NotFound)?;
            let real_parent = ensure_inside(&root, parent.canonicalize()?)?;
            Ok(real_parent.join(name))
        }
        Err(e) => Err(e.into()),
    }
}

// LEARN: takes `PathBuf` by value (ownership moves in) and gives it back inside `Ok`,
// so no copy is made. `starts_with` compares whole path components, not string prefixes.
fn ensure_inside(root: &Path, path: PathBuf) -> Result<PathBuf, FsError> {
    if path.starts_with(root) {
        Ok(path)
    } else {
        Err(FsError::OutsideProject)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    // Layout: <tmp>/project (the root) and <tmp>/outside (must stay unreachable).
    fn setup() -> (TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("project");
        let outside = tmp.path().join("outside");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(root.join("src/a.txt"), "a").unwrap();
        fs::write(outside.join("secret.txt"), "s").unwrap();
        (tmp, root, outside)
    }

    #[test]
    fn resolves_file_inside_root() {
        let (_t, root, _o) = setup();
        let got = resolve_in_root(&root, "src/a.txt").unwrap();
        assert_eq!(got, root.canonicalize().unwrap().join("src/a.txt"));
    }

    #[test]
    fn allows_dotdot_that_stays_inside() {
        let (_t, root, _o) = setup();
        let got = resolve_in_root(&root, "src/../src/a.txt").unwrap();
        assert_eq!(got, root.canonicalize().unwrap().join("src/a.txt"));
    }

    #[test]
    fn rejects_dotdot_escape() {
        let (_t, root, _o) = setup();
        let err = resolve_in_root(&root, "../outside/secret.txt").unwrap_err();
        assert!(matches!(err, FsError::OutsideProject));
    }

    #[test]
    fn rejects_absolute_path() {
        let (_t, root, o) = setup();
        let abs = o.join("secret.txt");
        let err = resolve_in_root(&root, abs.to_str().unwrap()).unwrap_err();
        assert!(matches!(err, FsError::OutsideProject));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_pointing_outside() {
        let (_t, root, o) = setup();
        std::os::unix::fs::symlink(&o, root.join("link")).unwrap();
        let err = resolve_in_root(&root, "link/secret.txt").unwrap_err();
        assert!(matches!(err, FsError::OutsideProject));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_dangling_symlink_even_for_new_files() {
        let (_t, root, o) = setup();
        // The link's target does not exist yet; writing through it would create a file outside.
        std::os::unix::fs::symlink(o.join("new.txt"), root.join("dangling")).unwrap();
        let err = resolve_in_root(&root, "dangling").unwrap_err();
        assert!(matches!(err, FsError::OutsideProject));
    }

    #[test]
    fn allows_nonexistent_file_whose_parent_is_inside() {
        let (_t, root, _o) = setup();
        let got = resolve_in_root(&root, "src/new.txt").unwrap();
        assert_eq!(got, root.canonicalize().unwrap().join("src/new.txt"));
    }

    #[test]
    fn rejects_nonexistent_file_whose_parent_is_outside() {
        let (_t, root, _o) = setup();
        let err = resolve_in_root(&root, "../outside/new.txt").unwrap_err();
        assert!(matches!(err, FsError::OutsideProject));
    }

    #[test]
    fn empty_rel_resolves_to_root() {
        let (_t, root, _o) = setup();
        let got = resolve_in_root(&root, "").unwrap();
        assert_eq!(got, root.canonicalize().unwrap());
    }
}
