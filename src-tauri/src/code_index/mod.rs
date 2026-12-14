// LEARN: `mod.rs` is the folder's index. Each `pub mod x;` is a file next to it, like
// `export * from "./x"`. `pub use` re-exports names so callers write `code_index::FileFacts`.
pub mod commands;
pub mod indexer;
pub mod language;
pub mod model;
pub mod resolve;
pub mod search;
pub mod state;
pub mod store;
pub mod tsconfig;
pub mod typescript;
pub mod usages;
pub mod watcher;

pub use language::{language_for_path, IndexError, Language};
pub use model::{Binding, FileFacts, ImportKind, RawCall, RawImport, Symbol, SymbolKind};
pub use resolve::{resolve_project, resolve_project_with, resolve_specifier, CallLink, Confidence, ImportResolution, IndexedFile, Resolution, ResolvedProject, SymbolRef};
pub use tsconfig::{load_tsconfig, TsConfig};
