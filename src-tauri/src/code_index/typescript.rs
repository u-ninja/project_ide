use std::collections::HashSet;
use std::path::Path;

use tree_sitter::{Node, Parser};

use super::language::{IndexError, Language};
use super::model::*;

/// TypeScript, TSX, JavaScript and JSX (one extractor, the grammar is chosen by extension).
pub struct TypeScriptLanguage;

impl Language for TypeScriptLanguage {
    fn id(&self) -> &'static str {
        "typescript"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"]
    }

    fn parse(&self, source: &str, path: &Path) -> Result<FileFacts, IndexError> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        // LEARN: each grammar crate exports a `LanguageFn`; `.into()` converts it to the
        // `tree_sitter::Language` the parser wants (like calling a converter).
        let grammar: tree_sitter::Language = match ext.as_str() {
            "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
            "ts" | "mts" | "cts" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            _ => tree_sitter_javascript::LANGUAGE.into(), // js, jsx, mjs, cjs (JSX included)
        };
        let mut parser = Parser::new();
        parser.set_language(&grammar).map_err(|e| IndexError::Parse(e.to_string()))?;
        let tree = parser.parse(source, None).ok_or_else(|| IndexError::Parse("the parser gave up".into()))?;
        Ok(extract(tree.root_node(), source.as_bytes()))
    }
}

/// A symbol whose body we are currently inside, so calls and nested symbols know their owner.
struct Scope {
    /// Identifies the syntax node that opened the scope, so we pop exactly when it ends.
    node_id: usize,
    symbol: usize,
    has_jsx: bool,
    /// Parameter and local variable names seen in this function, used to detect shadowing.
    locals: HashSet<String>,
}

struct Extractor<'a> {
    src: &'a [u8],
    facts: FileFacts,
    scopes: Vec<Scope>,
    /// `export { a }` / `export { a as b }`: (symbol name, public alias), applied once all symbols exist.
    export_specs: Vec<(String, Option<String>)>,
    /// `export default a;`
    default_name: Option<String>,
}

// LEARN: the tree is walked with an explicit cursor (goto_first_child / goto_next_sibling /
// goto_parent) instead of recursion. A recursive walk would overflow the stack on very deeply
// nested code (minified or generated files); this uses constant stack at any depth.
fn extract(root: Node, src: &[u8]) -> FileFacts {
    let mut x = Extractor { src, facts: FileFacts::default(), scopes: Vec::new(), export_specs: Vec::new(), default_name: None };
    x.facts.has_syntax_errors = root.has_error();
    let mut cursor = root.walk();
    loop {
        x.enter(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            x.leave(cursor.node());
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                x.finish();
                return x.facts;
            }
        }
    }
}

fn is_function_value(kind: &str) -> bool {
    matches!(kind, "arrow_function" | "function_expression" | "function" | "generator_function")
}

impl<'a> Extractor<'a> {
    fn text(&self, n: Node) -> &'a str {
        n.utf8_text(self.src).unwrap_or("")
    }

    fn line(n: Node) -> u32 {
        n.start_position().row as u32 + 1
    }

    fn field_text(&self, n: Node, field: &str) -> Option<&'a str> {
        n.child_by_field_name(field).map(|c| self.text(c))
    }

    /// The text of a string literal without its quotes.
    fn string_value(&self, n: Node) -> String {
        self.text(n).trim_matches(|c| c == '"' || c == '\'' || c == '`').to_string()
    }

    fn enter(&mut self, node: Node) {
        match node.kind() {
            "import_statement" => self.import_statement(node),
            "export_statement" => self.export_statement(node),
            "function_declaration" | "generator_function_declaration" => self.declare(node, SymbolKind::Function, true),
            "class_declaration" | "abstract_class_declaration" => self.declare(node, SymbolKind::Class, true),
            "method_definition" => self.declare(node, SymbolKind::Method, true),
            "public_field_definition" => {
                if node.child_by_field_name("value").is_some_and(|v| is_function_value(v.kind())) {
                    self.declare(node, SymbolKind::Method, true);
                }
            }
            "interface_declaration" => self.declare(node, SymbolKind::Interface, false),
            "type_alias_declaration" => self.declare(node, SymbolKind::TypeAlias, false),
            "enum_declaration" => self.declare(node, SymbolKind::Enum, false),
            "variable_declarator" => self.variable_declarator(node),
            "arrow_function" | "function_expression" | "function" | "generator_function" => {
                // `export default () => {}` has no name: record it as "default".
                if node.parent().is_some_and(|p| p.kind() == "export_statement") {
                    self.push_symbol("default".into(), SymbolKind::Function, node, true, true);
                    self.facts.default_export = Some(self.facts.symbols.len() - 1);
                }
                // `x => x()` (a single parameter without parentheses)
                if let Some(p) = node.child_by_field_name("parameter") {
                    let names = self.pattern_names(p);
                    self.add_locals(names);
                }
            }
            "formal_parameters" => {
                let names = self.pattern_names(node);
                self.add_locals(names);
            }
            "catch_clause" => {
                if let Some(p) = node.child_by_field_name("parameter") {
                    let names = self.pattern_names(p);
                    self.add_locals(names);
                }
            }
            "call_expression" => self.call_expression(node),
            "new_expression" => {
                if let Some(c) = node.child_by_field_name("constructor") {
                    self.record_callee(c, node);
                }
            }
            "jsx_element" | "jsx_fragment" => self.mark_jsx(),
            "jsx_self_closing_element" => {
                self.mark_jsx();
                self.jsx_usage(node);
            }
            "jsx_opening_element" => self.jsx_usage(node),
            _ => {}
        }
    }

    fn leave(&mut self, node: Node) {
        if self.scopes.last().is_some_and(|s| s.node_id == node.id()) {
            let scope = self.scopes.pop().expect("checked above");
            let symbol = &mut self.facts.symbols[scope.symbol];
            // A function with a capitalised name that returned JSX is a React component.
            if scope.has_jsx
                && symbol.kind == SymbolKind::Function
                && symbol.name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            {
                symbol.kind = SymbolKind::Component;
            }
        }
    }

    /// The symbol an `export { name }` refers to: a top-level one if there is one.
    fn find_symbol(&self, name: &str) -> Option<usize> {
        let top = self.facts.symbols.iter().position(|s| s.name == name && s.parent.is_none());
        top.or_else(|| self.facts.symbols.iter().position(|s| s.name == name))
    }

    fn finish(&mut self) {
        for (name, alias) in std::mem::take(&mut self.export_specs) {
            let Some(i) = self.find_symbol(&name) else { continue };
            match alias.as_deref() {
                None => self.facts.symbols[i].exported = true,
                Some("default") => self.facts.default_export = Some(i),
                Some(public) => self.facts.export_aliases.push((public.to_string(), i)),
            }
        }
        if let Some(name) = self.default_name.take() {
            if let Some(i) = self.find_symbol(&name) {
                self.facts.symbols[i].exported = true;
                self.facts.default_export = Some(i);
            }
        }
    }

    /// Every identifier bound by a parameter list or a declaration pattern (type annotations
    /// skipped). Slightly generous (default-value expressions are included), which only makes
    /// shadowing detection more cautious.
    fn pattern_names(&self, node: Node) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            match n.kind() {
                "identifier" | "shorthand_property_identifier_pattern" => out.push(self.text(n).to_string()),
                "type_annotation" => continue,
                _ => {}
            }
            let mut c = n.walk();
            for child in n.named_children(&mut c) {
                stack.push(child);
            }
        }
        out
    }

    fn add_locals(&mut self, names: Vec<String>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.locals.extend(names);
        }
    }

    fn is_local(&self, root: &str) -> bool {
        self.scopes.iter().any(|s| s.locals.contains(root))
    }

    fn is_default_export(node: Node) -> bool {
        node.parent().is_some_and(|p| p.kind() == "export_statement") && Self::has_anonymous_keyword(node.parent().unwrap(), "default")
    }

    fn push_symbol(&mut self, name: String, kind: SymbolKind, node: Node, exported: bool, scoped: bool) {
        let parent = self.scopes.last().map(|s| s.symbol);
        self.facts.symbols.push(Symbol {
            name,
            kind,
            start_line: Self::line(node),
            end_line: node.end_position().row as u32 + 1,
            exported,
            parent,
        });
        if scoped {
            self.scopes.push(Scope { node_id: node.id(), symbol: self.facts.symbols.len() - 1, has_jsx: false, locals: HashSet::new() });
        }
    }

    /// `export function f`, `export const f = ...`: true when an `export` statement without a
    /// source wraps this declaration (looking through `const`/`let`).
    fn is_exported(&self, node: Node) -> bool {
        let mut current = node.parent();
        for _ in 0..2 {
            match current {
                Some(p) if p.kind() == "export_statement" && p.child_by_field_name("source").is_none() => return true,
                Some(p) if matches!(p.kind(), "lexical_declaration" | "variable_declaration") => current = p.parent(),
                _ => return false,
            }
        }
        false
    }

    fn declare(&mut self, node: Node, kind: SymbolKind, scoped: bool) {
        let name = match self.field_text(node, "name") {
            Some(n) if !n.is_empty() => n.to_string(),
            // `export default class {}` and friends
            _ if node.parent().is_some_and(|p| p.kind() == "export_statement") => "default".to_string(),
            _ => return,
        };
        let exported = self.is_exported(node);
        self.push_symbol(name, kind, node, exported, scoped);
        if Self::is_default_export(node) {
            self.facts.default_export = Some(self.facts.symbols.len() - 1);
        }
    }

    fn variable_declarator(&mut self, node: Node) {
        let Some(name_node) = node.child_by_field_name("name") else { return };
        let is_fn = node.child_by_field_name("value").is_some_and(|v| is_function_value(v.kind()));
        if name_node.kind() == "identifier" {
            let name = self.text(name_node).to_string();
            let exported = self.is_exported(node);
            if is_fn {
                self.push_symbol(name, SymbolKind::Function, node, exported, true);
            } else if self.scopes.is_empty() && self.is_top_level_declaration(node) {
                self.push_symbol(name, SymbolKind::Variable, node, exported, false);
            }
        }
        // A local variable (or destructured names) inside a function can shadow an import.
        if !is_fn {
            let names = self.pattern_names(name_node);
            self.add_locals(names);
        }
    }

    fn is_top_level_declaration(&self, declarator: Node) -> bool {
        let Some(stmt) = declarator.parent().and_then(|d| d.parent()) else { return false };
        stmt.kind() == "program"
            || (stmt.kind() == "export_statement" && stmt.parent().is_some_and(|p| p.kind() == "program"))
    }

    fn mark_jsx(&mut self) {
        if let Some(scope) = self.scopes.last_mut() {
            if self.facts.symbols[scope.symbol].kind == SymbolKind::Function {
                scope.has_jsx = true;
            }
        }
    }

    fn current_caller(&self) -> Option<usize> {
        self.scopes
            .iter()
            .rev()
            .map(|s| s.symbol)
            .find(|&i| matches!(self.facts.symbols[i].kind, SymbolKind::Function | SymbolKind::Method | SymbolKind::Component))
    }

    /// `foo`, `api.users.get`, `this.save`. For `a().b()` (a member of a call result) only the
    /// method name `b` is kept; the inner `a()` is its own call.
    fn callee_name(&self, n: Node) -> Option<String> {
        match n.kind() {
            "identifier" => Some(self.text(n).to_string()),
            "member_expression" => {
                let flat: String = self.text(n).split_whitespace().collect::<String>().replace("?.", ".");
                if flat.contains('(') {
                    self.field_text(n, "property").map(str::to_string)
                } else {
                    Some(flat)
                }
            }
            _ => None,
        }
    }

    fn record_callee(&mut self, callee_node: Node, at: Node) {
        if let Some(callee) = self.callee_name(callee_node) {
            let caller = self.current_caller();
            let local = callee.split('.').next().is_some_and(|root| self.is_local(root));
            self.facts.calls.push(RawCall { callee, line: Self::line(at), caller, local });
        }
    }

    fn call_expression(&mut self, node: Node) {
        let Some(func) = node.child_by_field_name("function") else { return };
        let literal_arg = |this: &Self| {
            node.child_by_field_name("arguments")
                .and_then(|a| a.named_child(0))
                .filter(|a| matches!(a.kind(), "string" | "template_string"))
                .map(|a| this.string_value(a))
        };
        match func.kind() {
            "import" => {
                if let Some(spec) = literal_arg(self) {
                    self.push_dynamic(spec, node);
                }
            }
            "identifier" if self.text(func) == "require" => {
                if let Some(spec) = literal_arg(self) {
                    self.push_dynamic(spec, node);
                }
            }
            "super" => {}
            _ => self.record_callee(func, node),
        }
    }

    fn push_dynamic(&mut self, specifier: String, at: Node) {
        self.facts.imports.push(RawImport {
            specifier,
            kind: ImportKind::Dynamic,
            bindings: Vec::new(),
            type_only: false,
            line: Self::line(at),
        });
    }

    fn jsx_usage(&mut self, node: Node) {
        let Some(name) = node.child_by_field_name("name") else { return };
        let flat: String = self.text(name).split_whitespace().collect();
        // Lowercase tags are DOM elements; capitalised or dotted names are components.
        if flat.chars().next().is_some_and(|c| c.is_ascii_uppercase()) || flat.contains('.') {
            let caller = self.current_caller();
            let local = flat.split('.').next().is_some_and(|root| self.is_local(root));
            self.facts.calls.push(RawCall { callee: flat, line: Self::line(node), caller, local });
        }
    }

    fn has_anonymous_keyword(node: Node, keyword: &str) -> bool {
        let mut c = node.walk();
        let found = node.children(&mut c).any(|ch| !ch.is_named() && ch.kind() == keyword);
        found
    }

    fn import_statement(&mut self, node: Node) {
        let Some(source) = node.child_by_field_name("source") else { return };
        let specifier = self.string_value(source);
        let type_only = Self::has_anonymous_keyword(node, "type");
        let mut bindings = Vec::new();
        let (mut has_named, mut has_namespace, mut has_clause) = (false, false, false);

        let mut c = node.walk();
        let clause = node.named_children(&mut c).find(|n| n.kind() == "import_clause");
        if let Some(clause) = clause {
            has_clause = true;
            let mut cc = clause.walk();
            let parts: Vec<Node> = clause.named_children(&mut cc).collect();
            for part in parts {
                match part.kind() {
                    "identifier" => {
                        bindings.push(Binding { imported: "default".into(), local: self.text(part).into() });
                    }
                    "namespace_import" => {
                        has_namespace = true;
                        let mut nc = part.walk();
                        if let Some(id) = part.named_children(&mut nc).find(|n| n.kind() == "identifier") {
                            bindings.push(Binding { imported: "*".into(), local: self.text(id).into() });
                        }
                    }
                    "named_imports" => {
                        has_named = true;
                        let mut nc = part.walk();
                        let specs: Vec<Node> = part.named_children(&mut nc).filter(|n| n.kind() == "import_specifier").collect();
                        for s in specs {
                            let imported = self.field_text(s, "name").unwrap_or("").trim_matches('"').to_string();
                            let local = self.field_text(s, "alias").map(str::to_string).unwrap_or_else(|| imported.clone());
                            bindings.push(Binding { imported, local });
                        }
                    }
                    _ => {}
                }
            }
        }
        let kind = if !has_clause {
            ImportKind::SideEffect
        } else if has_named {
            ImportKind::Named
        } else if has_namespace {
            ImportKind::Namespace
        } else {
            ImportKind::Default
        };
        self.facts.imports.push(RawImport { specifier, kind, bindings, type_only, line: Self::line(node) });
    }

    fn export_statement(&mut self, node: Node) {
        let mut c = node.walk();
        let clause = node.named_children(&mut c).find(|n| n.kind() == "export_clause");
        let specs: Vec<Node> = match clause {
            Some(cl) => {
                let mut cc = cl.walk();
                cl.named_children(&mut cc).filter(|n| n.kind() == "export_specifier").collect()
            }
            None => Vec::new(),
        };

        if let Some(source) = node.child_by_field_name("source") {
            let specifier = self.string_value(source);
            let (kind, bindings) = if clause.is_some() {
                let bindings = specs
                    .iter()
                    .map(|s| {
                        let imported = self.field_text(*s, "name").unwrap_or("").to_string();
                        let local = self.field_text(*s, "alias").map(str::to_string).unwrap_or_else(|| imported.clone());
                        Binding { imported, local }
                    })
                    .collect();
                (ImportKind::ReExportNamed, bindings)
            } else {
                (ImportKind::ReExportAll, Vec::new())
            };
            self.facts.imports.push(RawImport {
                specifier,
                kind,
                bindings,
                type_only: Self::has_anonymous_keyword(node, "type"),
                line: Self::line(node),
            });
            return;
        }

        for s in specs {
            if let Some(name) = self.field_text(s, "name") {
                let alias = self.field_text(s, "alias").map(|a| a.trim_matches('"').to_string());
                self.export_specs.push((name.to_string(), alias));
            }
        }
        // `export default someName;`
        if let Some(v) = node.child_by_field_name("value").filter(|v| v.kind() == "identifier") {
            self.default_name = Some(self.text(v).to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::language::language_for_path;
    use super::*;

    fn parse(src: &str, file: &str) -> FileFacts {
        TypeScriptLanguage.parse(src, Path::new(file)).unwrap()
    }
    fn ts(src: &str) -> FileFacts {
        parse(src, "a.ts")
    }
    fn tsx(src: &str) -> FileFacts {
        parse(src, "a.tsx")
    }
    fn sym<'a>(f: &'a FileFacts, name: &str) -> &'a Symbol {
        f.symbols.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no symbol {name}: {:?}", f.symbols))
    }
    fn idx(f: &FileFacts, name: &str) -> usize {
        f.symbols.iter().position(|s| s.name == name).unwrap()
    }
    fn b(imported: &str, local: &str) -> Binding {
        Binding { imported: imported.into(), local: local.into() }
    }

    #[test]
    fn extracts_function_declaration() {
        let f = ts("export function add(a: number, b: number) {\n  return a + b;\n}\nfunction hidden() {}\n");
        let add = sym(&f, "add");
        assert_eq!((add.kind, add.start_line, add.end_line, add.exported), (SymbolKind::Function, 1, 3, true));
        let hidden = sym(&f, "hidden");
        assert_eq!((hidden.kind, hidden.start_line, hidden.exported, hidden.parent), (SymbolKind::Function, 4, false, None));
    }

    #[test]
    fn extracts_arrow_function_const_as_function() {
        let f = ts("const double = (n: number) => n * 2;\nexport const triple = function (n: number) { return n * 3; };\nconst limit = 10;\n");
        assert_eq!(sym(&f, "double").kind, SymbolKind::Function);
        assert!(!sym(&f, "double").exported);
        assert!(sym(&f, "triple").exported);
        assert_eq!(sym(&f, "triple").kind, SymbolKind::Function);
        assert_eq!(sym(&f, "limit").kind, SymbolKind::Variable);
    }

    #[test]
    fn extracts_class_with_methods_and_parent_links() {
        let f = ts("class Repo extends Base {\n  constructor() { super(); }\n  find(id: string) { return this.db.get(id); }\n  static create() { return new Repo(); }\n}\n");
        let class = idx(&f, "Repo");
        assert_eq!(f.symbols[class].kind, SymbolKind::Class);
        for m in ["constructor", "find", "create"] {
            assert_eq!(sym(&f, m).kind, SymbolKind::Method, "{m}");
            assert_eq!(sym(&f, m).parent, Some(class), "{m}");
        }
        // super() is not a call; the other two are attributed to their method.
        assert!(!f.calls.iter().any(|c| c.callee == "super"));
        let get = f.calls.iter().find(|c| c.callee == "this.db.get").unwrap();
        assert_eq!(get.caller, Some(idx(&f, "find")));
        let new = f.calls.iter().find(|c| c.callee == "Repo").unwrap();
        assert_eq!(new.caller, Some(idx(&f, "create")));
    }

    #[test]
    fn class_property_arrow_function_is_a_method() {
        let f = ts("class A {\n  handle = () => { go(); };\n}\n");
        let handle = sym(&f, "handle");
        assert_eq!((handle.kind, handle.parent), (SymbolKind::Method, Some(idx(&f, "A"))));
        assert_eq!(f.calls.iter().find(|c| c.callee == "go").unwrap().caller, Some(idx(&f, "handle")));
    }

    #[test]
    fn extracts_interface_type_alias_and_enum() {
        let f = ts("export interface User { id: string }\ntype Id = string | number;\nenum Role { Admin, User }\n");
        assert_eq!(sym(&f, "User").kind, SymbolKind::Interface);
        assert!(sym(&f, "User").exported);
        assert_eq!(sym(&f, "Id").kind, SymbolKind::TypeAlias);
        assert_eq!(sym(&f, "Role").kind, SymbolKind::Enum);
    }

    #[test]
    fn marks_named_and_default_exports() {
        let f = ts("export function one() {}\nfunction two() {}\nfunction three() {}\nexport { two };\nexport default three;\n");
        assert!(sym(&f, "one").exported && sym(&f, "two").exported && sym(&f, "three").exported);
        let g = ts("export default () => { run(); };\n");
        let d = sym(&g, "default");
        assert_eq!((d.kind, d.exported), (SymbolKind::Function, true));
        assert_eq!(g.calls[0].caller, Some(idx(&g, "default")));
        let h = ts("function a() {}\nexport { a as b };\n");
        assert!(!sym(&h, "a").exported, "an aliased export is public under its alias, not its own name");
    }

    #[test]
    fn tsx_function_returning_jsx_is_a_component() {
        let f = tsx("export function Button() { return <button>x</button>; }\nconst Card = () => <div />;\nfunction render() { return <div />; }\nfunction helper() { return 1; }\n");
        assert_eq!(sym(&f, "Button").kind, SymbolKind::Component);
        assert_eq!(sym(&f, "Card").kind, SymbolKind::Component);
        assert_eq!(sym(&f, "render").kind, SymbolKind::Function, "lowercase is not a component");
        assert_eq!(sym(&f, "helper").kind, SymbolKind::Function);
    }

    #[test]
    fn jsx_usage_of_a_component_is_recorded_as_a_call() {
        let f = tsx("function App() { return <Layout><Button.Primary /><div /></Layout>; }\n");
        let callees: Vec<_> = f.calls.iter().map(|c| c.callee.as_str()).collect();
        assert!(callees.contains(&"Layout") && callees.contains(&"Button.Primary"), "{callees:?}");
        assert!(!callees.contains(&"div"));
        assert!(f.calls.iter().all(|c| c.caller == Some(idx(&f, "App"))));
    }

    #[test]
    fn extracts_named_default_namespace_and_side_effect_imports() {
        let f = ts("import React from \"react\";\nimport * as path from \"node:path\";\nimport { a, b as c } from \"./x\";\nimport def, { d } from \"./y\";\nimport \"./side-effect.css\";\n");
        let kinds: Vec<_> = f.imports.iter().map(|i| i.kind).collect();
        assert_eq!(kinds, [ImportKind::Default, ImportKind::Namespace, ImportKind::Named, ImportKind::Named, ImportKind::SideEffect]);
        assert_eq!(f.imports[0].bindings, [b("default", "React")]);
        assert_eq!(f.imports[1].bindings, [b("*", "path")]);
        assert_eq!(f.imports[2].specifier, "./x");
        assert_eq!(f.imports[2].line, 3);
        assert_eq!(f.imports[3].bindings, [b("default", "def"), b("d", "d")]);
        assert!(f.imports[4].bindings.is_empty());
    }

    #[test]
    fn renamed_import_keeps_imported_and_local_names() {
        let f = ts("import { original as alias } from \"./m\";\n");
        assert_eq!(f.imports[0].bindings, [b("original", "alias")]);
    }

    #[test]
    fn extracts_reexports_named_and_star() {
        let f = ts("export * from \"./a\";\nexport { x, y as z } from \"./b\";\n");
        assert_eq!((f.imports[0].kind, f.imports[0].specifier.as_str()), (ImportKind::ReExportAll, "./a"));
        assert_eq!(f.imports[1].kind, ImportKind::ReExportNamed);
        assert_eq!(f.imports[1].bindings, [b("x", "x"), b("y", "z")]);
    }

    #[test]
    fn type_only_imports_are_flagged() {
        let f = ts("import type { T } from \"./t\";\nimport { v } from \"./v\";\n");
        assert!(f.imports[0].type_only);
        assert!(!f.imports[1].type_only);
    }

    #[test]
    fn literal_dynamic_import_and_require_are_recorded_and_computed_ones_are_not() {
        let f = ts("async function load(name: string) {\n  const m = await import(\"./lazy\");\n  const n = import(name);\n  const fs = require(\"fs\");\n  require(name);\n}\n");
        let dynamic: Vec<_> = f.imports.iter().map(|i| (i.kind, i.specifier.as_str())).collect();
        assert_eq!(dynamic, [(ImportKind::Dynamic, "./lazy"), (ImportKind::Dynamic, "fs")]);
        assert!(!f.calls.iter().any(|c| c.callee == "import" || c.callee == "require"));
    }

    #[test]
    fn calls_record_callee_line_and_enclosing_symbol() {
        let f = ts("function a() {\n  b();\n}\nfunction b() {}\nfoo();\n");
        assert_eq!(f.calls.len(), 2);
        assert_eq!((f.calls[0].callee.as_str(), f.calls[0].line, f.calls[0].caller), ("b", 2, Some(idx(&f, "a"))));
        assert_eq!((f.calls[1].callee.as_str(), f.calls[1].line, f.calls[1].caller), ("foo", 5, None));
    }

    #[test]
    fn member_calls_keep_the_object_path() {
        let f = ts("function f() { api.users.get(1); this.save(); a().b(); }\n");
        let callees: Vec<_> = f.calls.iter().map(|c| c.callee.as_str()).collect();
        assert!(callees.contains(&"api.users.get"), "{callees:?}");
        assert!(callees.contains(&"this.save"));
        assert!(callees.contains(&"a") && callees.contains(&"b"), "chained calls keep the method name");
    }

    #[test]
    fn syntax_error_returns_partial_facts_and_flag() {
        let f = ts("function ok() {}\nfunction broken( {\n");
        assert!(f.has_syntax_errors);
        assert_eq!(sym(&f, "ok").kind, SymbolKind::Function);
    }

    #[test]
    fn clean_files_are_not_flagged() {
        assert!(!ts("const a = 1;\n").has_syntax_errors);
    }

    #[test]
    fn ts_and_tsx_use_their_own_grammar() {
        assert!(!ts("const a = <string>b;").has_syntax_errors, "angle-bracket assertion is valid TS");
        assert!(!tsx("const a = <div>hi</div>;").has_syntax_errors, "JSX is valid TSX");
        assert!(ts("const a = <div>hi</div>;").has_syntax_errors, "JSX is not valid in a .ts file");
    }

    #[test]
    fn javascript_and_jsx_parse_without_type_syntax() {
        let f = parse("export function App() { return <div />; }\n", "a.jsx");
        assert_eq!(sym(&f, "App").kind, SymbolKind::Component);
        assert!(!parse("const x = require(\"y\");\nmodule.exports = { x };\n", "a.cjs").has_syntax_errors);
    }

    #[test]
    fn unicode_names_and_lines_survive() {
        let f = ts("// ünïcode comment\nfunction héllo() {}\n");
        let s = sym(&f, "héllo");
        assert_eq!(s.start_line, 2);
    }

    #[test]
    fn very_deep_nesting_does_not_overflow_the_stack() {
        let src = format!("const x = {}1{};\n", "[".repeat(20_000), "]".repeat(20_000));
        assert!(TypeScriptLanguage.parse(&src, Path::new("deep.ts")).is_ok());
    }

    #[test]
    fn language_for_path_matches_known_extensions_and_rejects_others() {
        for ok in ["a.ts", "a.tsx", "a.js", "a.jsx", "a.mjs", "a.cjs", "a.mts", "a.cts", "x/y/z.d.ts", "A.TS"] {
            assert!(language_for_path(Path::new(ok)).is_some(), "{ok}");
        }
        for no in ["a.rs", "a.json", "Makefile", "a", "a.tsx.bak"] {
            assert!(language_for_path(Path::new(no)).is_none(), "{no}");
        }
    }


    #[test]
    fn default_export_records_which_symbol() {
        let f = ts("export default function Foo() {}\n");
        assert_eq!(f.default_export, Some(idx(&f, "Foo")));
        let g = ts("function A() {}\nexport default A;\n");
        assert_eq!(g.default_export, Some(idx(&g, "A")));
        let h = ts("export default () => {};\n");
        assert_eq!(h.default_export, Some(idx(&h, "default")));
        let i = ts("export default class Widget {}\n");
        assert_eq!(i.default_export, Some(idx(&i, "Widget")));
        assert_eq!(ts("const x = 1;\n").default_export, None);
    }

    #[test]
    fn export_alias_is_recorded_with_its_public_name() {
        let f = ts("function a() {}\nfunction c() {}\nexport { a as b, c as default };\n");
        assert_eq!(f.export_aliases, [("b".to_string(), idx(&f, "a"))]);
        assert_eq!(f.default_export, Some(idx(&f, "c")));
    }

    #[test]
    fn calls_on_parameters_and_locals_are_marked_local() {
        let f = ts("function f(cb, { onDone }) {\n  const run = make();\n  cb();\n  onDone();\n  run();\n  other();\n}\nfunction g() { f(); }\n");
        let local = |name: &str| f.calls.iter().find(|c| c.callee == name).unwrap().local;
        assert!(local("cb") && local("onDone") && local("run"));
        assert!(!local("make") && !local("other") && !local("f"));
    }

    #[test]
    fn arrow_callback_parameters_shadow_too() {
        let f = ts("function f(items) { items.map((x) => x()); items.forEach(y => y()); }\n");
        assert!(f.calls.iter().find(|c| c.callee == "x").unwrap().local);
        assert!(f.calls.iter().find(|c| c.callee == "y").unwrap().local);
    }

    #[test]
    fn jsx_on_a_local_component_is_marked_local() {
        let f = tsx("function App({ Comp }) { return <Comp />; }\n");
        assert!(f.calls.iter().find(|c| c.callee == "Comp").unwrap().local);
    }

    /// Measurement, not a unit test: `NJCODE_CORPUS=/path/to/repo cargo test corpus_parse -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn corpus_parse_counts() {
        let Ok(root) = std::env::var("NJCODE_CORPUS") else { return };
        let skip = ["node_modules", ".next", "dist", ".git", "target", "build", "coverage"];
        let mut stack = vec![std::path::PathBuf::from(root)];
        let (mut files, mut errors, mut symbols, mut imports, mut calls, mut failed) = (0, 0, 0, 0, 0, 0);
        let mut worst: Vec<String> = Vec::new();
        let started = std::time::Instant::now();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if path.is_dir() {
                    if !skip.contains(&name.as_str()) && !entry.file_type().unwrap().is_symlink() {
                        stack.push(path);
                    }
                    continue;
                }
                let Some(lang) = language_for_path(&path) else { continue };
                let Ok(source) = std::fs::read_to_string(&path) else { continue };
                if source.len() > 1_000_000 {
                    continue;
                }
                files += 1;
                match lang.parse(&source, &path) {
                    Ok(f) => {
                        symbols += f.symbols.len();
                        imports += f.imports.len();
                        calls += f.calls.len();
                        if f.has_syntax_errors {
                            errors += 1;
                            if worst.len() < 8 {
                                worst.push(path.display().to_string());
                            }
                        }
                    }
                    Err(_) => failed += 1,
                }
            }
        }
        println!("files {files}, parse failures {failed}, files with syntax errors {errors}");
        println!("symbols {symbols}, imports {imports}, calls {calls}");
        println!("time {:?}", started.elapsed());
        for w in worst {
            println!("  syntax errors: {w}");
        }
    }
}
