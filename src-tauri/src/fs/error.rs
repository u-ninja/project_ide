use serde::Serialize;
use thiserror::Error;

// LEARN: an enum is a tagged union (like a TS discriminated union). Each variant is one
// failure the frontend can tell apart. `thiserror` derives `Display` from #[error(..)];
// `Serialize` makes Tauri send it as JSON like {"kind":"stale","detail":{"currentMtimeMs":5}}.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FsError {
    #[error("no project is open")]
    NoProject,
    #[error("path is outside the project")]
    OutsideProject,
    #[error("not found")]
    NotFound,
    #[error("file is not UTF-8 text")]
    NotText,
    #[error("file is too large ({bytes} bytes)")]
    TooLarge { bytes: u64 },
    #[error("file changed on disk")]
    Stale { current_mtime_ms: u64 },
    #[error("{0}")]
    Io(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // The frontend matches on these exact shapes (src/types/fs.ts mirrors them).
    #[test]
    fn serializes_unit_and_struct_variants_for_the_frontend() {
        assert_eq!(serde_json::to_value(FsError::OutsideProject).unwrap(), json!({"kind": "outsideProject"}));
        assert_eq!(
            serde_json::to_value(FsError::Stale { current_mtime_ms: 5 }).unwrap(),
            json!({"kind": "stale", "detail": {"currentMtimeMs": 5}})
        );
        assert_eq!(serde_json::to_value(FsError::Io("x".into())).unwrap(), json!({"kind": "io", "detail": "x"}));
    }
}

// LEARN: `From` lets `?` convert errors automatically: `fs::read(p)?` turns an io::Error
// into FsError. io::Error is not Serialize, so we keep only its message.
impl From<std::io::Error> for FsError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::NotFound => FsError::NotFound,
            _ => FsError::Io(e.to_string()),
        }
    }
}
