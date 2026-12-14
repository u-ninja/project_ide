use std::path::Path;

use thiserror::Error;

use super::model::FileFacts;
use super::typescript::TypeScriptLanguage;

#[derive(Debug, Error)]
pub enum IndexError {
    #[error("could not parse: {0}")]
    Parse(String),
    #[error("{0}")]
    Io(String),
    #[error("index database: {0}")]
    Store(String),
    #[error("indexing was cancelled")]
    Cancelled,
    /// The user's search text is not valid (e.g. a broken regular expression).
    #[error("{0}")]
    Query(String),
}

// LEARN: `From` lets `?` convert a rusqlite error into ours automatically.
impl From<rusqlite::Error> for IndexError {
    fn from(e: rusqlite::Error) -> Self {
        IndexError::Store(e.to_string())
    }
}

impl From<std::io::Error> for IndexError {
    fn from(e: std::io::Error) -> Self {
        IndexError::Io(e.to_string())
    }
}

// LEARN: a `trait` is an interface: a set of methods a type promises to have. `Sync` means it is
// safe to share between threads (the indexer may parse files on several). Adding a language later
// (Rust, Python) means writing one more type that implements this trait.
pub trait Language: Sync {
    fn id(&self) -> &'static str;
    fn extensions(&self) -> &'static [&'static str];
    /// Reads `source` (the contents of `path`) into facts. Error-tolerant: a file with syntax
    /// errors still returns whatever could be read, with `has_syntax_errors` set.
    fn parse(&self, source: &str, path: &Path) -> Result<FileFacts, IndexError>;
}

// LEARN: `static` is a value that lives for the whole program, so a reference to it is
// `&'static` (the `'static` lifetime: "valid forever"). `&dyn Language` is a reference to
// "some type implementing Language", like a TS interface-typed variable.
static TYPESCRIPT: TypeScriptLanguage = TypeScriptLanguage;

/// The language that handles this file, chosen by extension, or `None` if it is not indexed.
pub fn language_for_path(path: &Path) -> Option<&'static dyn Language> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let all: [&'static dyn Language; 1] = [&TYPESCRIPT];
    all.into_iter().find(|l| l.extensions().contains(&ext.as_str()))
}
