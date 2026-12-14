use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use jsonc_parser::ParseOptions;

/// The parts of `tsconfig.json` / `jsconfig.json` that decide where an import points.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsConfig {
    /// `compilerOptions.baseUrl`, as an absolute directory.
    pub base_url: Option<PathBuf>,
    /// `compilerOptions.paths`: (pattern, targets), e.g. `("@/*", ["./*"])`.
    pub paths: Vec<(String, Vec<String>)>,
    /// The directory `paths` targets are relative to: `baseUrl` when set, else the directory of
    /// the config that defines `paths`.
    pub paths_base: PathBuf,
}

/// Collapses `.` and `..` without touching the filesystem (so it works on paths that do not exist).
pub(crate) fn normalize_path(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// What one config file says, after following its `extends` chain.
struct RawConfig {
    base_url: Option<PathBuf>,
    /// The `paths` list and the directory of the config that defined it.
    paths: Option<(Vec<(String, Vec<String>)>, PathBuf)>,
}

fn read_config(path: &Path, seen: &mut HashSet<PathBuf>) -> Option<RawConfig> {
    // A config that extends itself (directly or in a loop) is read once.
    if !seen.insert(normalize_path(path)) {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    // LEARN: `parse_to_serde_value` accepts comments and trailing commas (tsconfig.json is JSONC,
    // not strict JSON). `::<serde_json::Value>` picks the output type, like a generic argument.
    let value: serde_json::Value = jsonc_parser::parse_to_serde_value(&text, &ParseOptions::default()).ok()?;
    let dir = path.parent()?.to_path_buf();

    let mut raw = RawConfig { base_url: None, paths: None };
    // Only a relative `extends` is followed; a package (`@tsconfig/node18/...`) is ignored.
    if let Some(ext) = value.get("extends").and_then(|v| v.as_str()).filter(|e| e.starts_with('.')) {
        let mut parent = dir.join(ext);
        if parent.extension().is_none() {
            parent.set_extension("json");
        }
        if let Some(inherited) = read_config(&parent, seen) {
            raw = inherited;
        }
    }
    let options = value.get("compilerOptions");
    if let Some(base) = options.and_then(|o| o.get("baseUrl")).and_then(|v| v.as_str()) {
        raw.base_url = Some(normalize_path(&dir.join(base)));
    }
    if let Some(paths) = options.and_then(|o| o.get("paths")).and_then(|v| v.as_object()) {
        let list = paths
            .iter()
            .map(|(pattern, targets)| {
                let targets = targets
                    .as_array()
                    .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                (pattern.clone(), targets)
            })
            .collect();
        raw.paths = Some((list, dir));
    }
    Some(raw)
}

fn build(config: &Path, project_root: &Path) -> TsConfig {
    let mut seen = HashSet::new();
    match read_config(config, &mut seen) {
        Some(raw) => {
            let (paths, paths_dir) = raw
                .paths
                .unwrap_or_else(|| (Vec::new(), config.parent().unwrap_or(project_root).to_path_buf()));
            let paths_base = raw.base_url.clone().unwrap_or(paths_dir);
            TsConfig { base_url: raw.base_url, paths, paths_base }
        }
        None => TsConfig { paths_base: project_root.to_path_buf(), ..TsConfig::default() },
    }
}

/// The nearest `tsconfig.json` (or `jsconfig.json`) at or above `file_dir`, stopping at
/// `project_root`. JSON with comments and trailing commas is accepted; a relative `extends` is
/// followed. Anything unreadable yields the empty default (relative imports still resolve).
pub fn load_tsconfig(project_root: &Path, file_dir: &Path) -> TsConfig {
    let mut dir = file_dir.to_path_buf();
    loop {
        for name in ["tsconfig.json", "jsconfig.json"] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return build(&candidate, project_root);
            }
        }
        if dir == project_root || !dir.starts_with(project_root) {
            break;
        }
        match dir.parent() {
            Some(parent) => dir = parent.to_path_buf(),
            None => break,
        }
    }
    TsConfig { paths_base: project_root.to_path_buf(), ..TsConfig::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(dir: &Path, rel: &str, content: &str) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, content).unwrap();
    }
    fn paths(entries: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
        entries.iter().map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect())).collect()
    }

    #[test]
    fn tsconfig_with_comments_and_trailing_commas_parses() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "tsconfig.json", "{\n  // a comment\n  \"compilerOptions\": {\n    /* block */ \"baseUrl\": \".\",\n    \"paths\": { \"@/*\": [\"./src/*\",], },\n  },\n}\n");
        let cfg = load_tsconfig(t.path(), t.path());
        assert_eq!(cfg.paths, paths(&[("@/*", &["./src/*"])]));
        assert_eq!(cfg.base_url, Some(t.path().to_path_buf()));
        assert_eq!(cfg.paths_base, t.path().to_path_buf());
    }

    #[test]
    fn strings_containing_double_slashes_are_not_treated_as_comments() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@url/*\": [\"http://x/*\"] } } }");
        assert_eq!(load_tsconfig(t.path(), t.path()).paths, paths(&[("@url/*", &["http://x/*"])]));
    }

    #[test]
    fn paths_without_base_url_are_relative_to_the_config_directory() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "client/tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./*\"] } } }");
        let cfg = load_tsconfig(t.path(), &t.path().join("client/app"));
        assert_eq!(cfg.base_url, None);
        assert_eq!(cfg.paths_base, t.path().join("client"));
    }

    #[test]
    fn nearest_config_wins_for_a_nested_project() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@root/*\": [\"./*\"] } } }");
        write(t.path(), "client/tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./*\"] } } }");
        assert_eq!(load_tsconfig(t.path(), &t.path().join("client/app")).paths, paths(&[("@/*", &["./*"])]));
        assert_eq!(load_tsconfig(t.path(), &t.path().join("server")).paths, paths(&[("@root/*", &["./*"])]));
    }

    #[test]
    fn extends_a_relative_file_and_the_child_overrides() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "base/tsconfig.base.json", "{ \"compilerOptions\": { \"paths\": { \"@lib/*\": [\"lib/*\"] } } }");
        write(t.path(), "tsconfig.json", "{ \"extends\": \"./base/tsconfig.base.json\" }");
        let inherited = load_tsconfig(t.path(), t.path());
        assert_eq!(inherited.paths, paths(&[("@lib/*", &["lib/*"])]));
        assert_eq!(inherited.paths_base, t.path().join("base"), "paths are relative to the config that defines them");

        write(t.path(), "tsconfig.json", "{ \"extends\": \"./base/tsconfig.base.json\", \"compilerOptions\": { \"paths\": { \"@mine/*\": [\"mine/*\"] } } }");
        assert_eq!(load_tsconfig(t.path(), t.path()).paths, paths(&[("@mine/*", &["mine/*"])]), "the child's paths replace the parent's");
    }

    #[test]
    fn extends_a_package_is_ignored_without_failing() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "tsconfig.json", "{ \"extends\": \"@tsconfig/node18/tsconfig.json\", \"compilerOptions\": { \"baseUrl\": \"src\" } }");
        assert_eq!(load_tsconfig(t.path(), t.path()).base_url, Some(t.path().join("src")));
    }

    #[test]
    fn extends_cycle_terminates() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.json", "{ \"extends\": \"./b.json\" }");
        write(t.path(), "b.json", "{ \"extends\": \"./a.json\" }");
        write(t.path(), "tsconfig.json", "{ \"extends\": \"./a.json\" }");
        let _ = load_tsconfig(t.path(), t.path()); // must return
    }

    #[test]
    fn jsconfig_is_read_when_there_is_no_tsconfig() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "jsconfig.json", "{ \"compilerOptions\": { \"baseUrl\": \"src\" } }");
        assert_eq!(load_tsconfig(t.path(), t.path()).base_url, Some(t.path().join("src")));
    }

    #[test]
    fn no_config_or_a_broken_one_gives_the_empty_default() {
        let t = tempfile::tempdir().unwrap();
        let none = load_tsconfig(t.path(), t.path());
        assert_eq!((none.base_url.clone(), none.paths.clone()), (None, vec![]));
        write(t.path(), "tsconfig.json", "{ this is not json");
        let broken = load_tsconfig(t.path(), t.path());
        assert_eq!((broken.base_url, broken.paths), (None, vec![]));
    }

    #[test]
    fn the_search_stops_at_the_project_root() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "tsconfig.json", "{ \"compilerOptions\": { \"baseUrl\": \"outer\" } }");
        let project = t.path().join("project");
        fs::create_dir_all(&project).unwrap();
        assert_eq!(load_tsconfig(&project, &project).base_url, None, "a config above the project root is not used");
    }
}
