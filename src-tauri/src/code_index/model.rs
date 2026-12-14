// Plain data produced by parsing one file. No tree-sitter types leak out of the parser, so the
// resolver, the store and the UI only ever see these structs.

// LEARN: `#[derive(...)]` generates trait impls (like auto-generating `toString`/`equals`).
// Debug = printable, Clone = copyable, PartialEq = `==`, Serialize = JSON for the frontend.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SymbolKind {
    Function,
    Class,
    Method,
    Interface,
    TypeAlias,
    Enum,
    Variable,
    Component,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    /// 1-based, inclusive.
    pub start_line: u32,
    pub end_line: u32,
    pub exported: bool,
    /// Index of the enclosing symbol in `FileFacts.symbols` (a method's class, a nested
    /// function's outer function).
    pub parent: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    Named,
    Default,
    Namespace,
    SideEffect,
    ReExportNamed,
    ReExportAll,
    /// `import("x")` or `require("x")` with a literal argument.
    Dynamic,
}

/// `imported` is the name in the other file (`"default"` for a default import, `"*"` for a
/// namespace import); `local` is the name used in this file. For a re-export `export { a as b }
/// from "x"`, `imported` is `a` and `local` is `b` (the name this file exports).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub imported: String,
    pub local: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawImport {
    pub specifier: String,
    pub kind: ImportKind,
    pub bindings: Vec<Binding>,
    pub type_only: bool,
    pub line: u32,
}

/// A call site: `foo()` has callee `foo`, `api.users.get()` has `api.users.get`, `new Foo()` has
/// `Foo`, and a JSX use `<Button.Primary />` has `Button.Primary`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCall {
    pub callee: String,
    pub line: u32,
    /// Index of the function/method/component the call is inside; `None` at module level.
    pub caller: Option<usize>,
    /// The callee's first name is a parameter or local variable of an enclosing function, so it
    /// cannot be the import or declaration of the same name (shadowing).
    pub local: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileFacts {
    pub symbols: Vec<Symbol>,
    pub imports: Vec<RawImport>,
    pub calls: Vec<RawCall>,
    /// The file did not parse cleanly; the facts hold whatever could be read.
    pub has_syntax_errors: bool,
    /// Which symbol is the file's default export (`export default function Foo`, `export default
    /// Foo;`, `export { Foo as default }`).
    pub default_export: Option<usize>,
    /// `export { a as b }`: the public name `b` and the index of the symbol `a`.
    pub export_aliases: Vec<(String, usize)>,
}

// LEARN: `impl` blocks add methods to a type. These two functions convert between the enum and
// the short text stored in SQLite (an enum has no built-in "to string" in Rust).
impl SymbolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SymbolKind::Function => "function",
            SymbolKind::Class => "class",
            SymbolKind::Method => "method",
            SymbolKind::Interface => "interface",
            SymbolKind::TypeAlias => "type_alias",
            SymbolKind::Enum => "enum",
            SymbolKind::Variable => "variable",
            SymbolKind::Component => "component",
        }
    }
    pub fn parse(s: &str) -> Option<SymbolKind> {
        Some(match s {
            "function" => SymbolKind::Function,
            "class" => SymbolKind::Class,
            "method" => SymbolKind::Method,
            "interface" => SymbolKind::Interface,
            "type_alias" => SymbolKind::TypeAlias,
            "enum" => SymbolKind::Enum,
            "variable" => SymbolKind::Variable,
            "component" => SymbolKind::Component,
            _ => return None,
        })
    }
}

impl ImportKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ImportKind::Named => "named",
            ImportKind::Default => "default",
            ImportKind::Namespace => "namespace",
            ImportKind::SideEffect => "side_effect",
            ImportKind::ReExportNamed => "reexport_named",
            ImportKind::ReExportAll => "reexport_all",
            ImportKind::Dynamic => "dynamic",
        }
    }
    pub fn parse(s: &str) -> Option<ImportKind> {
        Some(match s {
            "named" => ImportKind::Named,
            "default" => ImportKind::Default,
            "namespace" => ImportKind::Namespace,
            "side_effect" => ImportKind::SideEffect,
            "reexport_named" => ImportKind::ReExportNamed,
            "reexport_all" => ImportKind::ReExportAll,
            "dynamic" => ImportKind::Dynamic,
            _ => return None,
        })
    }
}
