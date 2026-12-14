// LEARN: `mod.rs` is the folder's index. Each `pub mod x;` is a file next to it, like
// `export * from "./x"`. `pub use` re-exports names so callers write `code_index::FileFacts`.
pub mod language;
pub mod model;
pub mod typescript;

pub use language::{language_for_path, IndexError, Language};
pub use model::{Binding, FileFacts, ImportKind, RawCall, RawImport, Symbol, SymbolKind};
