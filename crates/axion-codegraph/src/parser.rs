//! Multi-language Tree-sitter AST symbol, structured call-site, import, and intraprocedural
//! def-use extractor (`Feature 018`, `ADR-0016`).

use crate::CodeGraphError;
use axion_storage::schema::CodeSymbolKind;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use tree_sitter::{Language, Node, Parser};

/// Structured call site extracted from a function/method body (preserves qualifier so calls are
/// NEVER broadcast by bare name across unrelated modules — fixes Issue `#2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedCallSite {
    pub raw_expr: String,
    pub qualifier: Option<String>,
    pub callee_name: String,
    pub line: u32,
}

/// Intraprocedural def-use edge within a single function/method body (Layer 3 of bounded CPG,
/// `ADR-0016`: no interprocedural, points-to, alias, or taint analysis in v1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalDefUse {
    pub var_name: String,
    pub def_line: u32,
    pub use_line: u32,
}

/// Parsed import binding extracted from a source file for lexical cross-file call/import edges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedBinding {
    pub raw_statement: String,
    pub module_hint: String,
    pub imported_symbols: Vec<String>,
}

/// Extracted symbol declaration from a single source file.
#[derive(Debug, Clone)]
pub struct ExtractedSymbol {
    pub name: String,
    pub kind: CodeSymbolKind,
    pub parent_symbol: Option<String>,
    pub start_line: u32,
    pub end_line: u32,
    pub signature: String,
    /// Callee identifier names (kept for compatibility).
    pub callees: Vec<String>,
    /// Structured call sites preserving module/receiver qualifiers (`ADR-0016`).
    pub call_sites: Vec<ExtractedCallSite>,
    /// Intraprocedural def-use edges inside this symbol's body (`ADR-0016` Layer 3).
    pub def_use_edges: Vec<LocalDefUse>,
}

/// Extracted file-level AST summary.
#[derive(Debug, Clone)]
pub struct ParsedFile {
    pub language: String,
    pub symbols: Vec<ExtractedSymbol>,
    pub imports: Vec<String>,
    pub import_bindings: Vec<ImportedBinding>,
    pub line_count: u32,
    pub is_generated: bool,
}

/// Detects supported language & Tree-sitter grammar by file extension.
#[must_use]
pub fn language_for_path(path: &Path) -> Option<(&'static str, Language)> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "rs" => Some(("rust", tree_sitter_rust::LANGUAGE.into())),
        "ts" | "js" | "mjs" | "cjs" => Some((
            "typescript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        )),
        "tsx" | "jsx" => Some(("tsx", tree_sitter_typescript::LANGUAGE_TSX.into())),
        "py" => Some(("python", tree_sitter_python::LANGUAGE.into())),
        "go" => Some(("go", tree_sitter_go::LANGUAGE.into())),
        _ => None,
    }
}

/// Returns `true` if the path or leading header indicates a machine-generated source file (§7).
#[must_use]
pub fn is_generated_source(path: &Path, source: &str) -> bool {
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if fname.ends_with(".pb.rs")
        || fname.ends_with(".pb.go")
        || fname.ends_with("_pb2.py")
        || fname.contains(".generated.")
        || fname.ends_with(".gen.ts")
        || fname.ends_with(".min.js")
    {
        return true;
    }
    for line in source.lines().take(5) {
        let lower = line.to_ascii_lowercase();
        if lower.contains("@generated")
            || lower.contains("code generated")
            || lower.contains("auto-generated")
            || lower.contains("do not edit")
        {
            return true;
        }
    }
    false
}

/// Parses `source` with Tree-sitter and extracts symbols, structured call sites, imports, and
/// intraprocedural def-use chains.
pub fn parse_source_file(path: &Path, source: &str) -> Result<Option<ParsedFile>, CodeGraphError> {
    let Some((lang_name, language)) = language_for_path(path) else {
        return Ok(None);
    };

    let line_count = u32::try_from(source.lines().count()).unwrap_or(u32::MAX);
    if is_generated_source(path, source) {
        return Ok(Some(ParsedFile {
            language: lang_name.to_string(),
            symbols: Vec::new(),
            imports: Vec::new(),
            import_bindings: Vec::new(),
            line_count,
            is_generated: true,
        }));
    }

    let mut parser = Parser::new();
    parser
        .set_language(&language)
        .map_err(|err| CodeGraphError::Parse(format!("{}: {err}", path.display())))?;

    let tree = parser
        .parse(source, None)
        .ok_or_else(|| CodeGraphError::Parse(format!("failed to parse {}", path.display())))?;

    let mut symbols = Vec::new();
    let mut imports = Vec::new();
    let mut import_bindings = Vec::new();
    let bytes = source.as_bytes();

    walk_declarations(
        tree.root_node(),
        bytes,
        lang_name,
        None,
        &mut symbols,
        &mut imports,
        &mut import_bindings,
    );

    Ok(Some(ParsedFile {
        language: lang_name.to_string(),
        symbols,
        imports,
        import_bindings,
        line_count,
        is_generated: false,
    }))
}

fn walk_declarations(
    node: Node<'_>,
    source: &[u8],
    lang: &str,
    enclosing_parent: Option<&str>,
    symbols: &mut Vec<ExtractedSymbol>,
    imports: &mut Vec<String>,
    import_bindings: &mut Vec<ImportedBinding>,
) {
    let kind_str = node.kind();

    // Capture imports for Layer 2 dependency tracking & lexical call resolution.
    if matches!(
        kind_str,
        "use_declaration" | "import_statement" | "import_from_statement" | "import_spec"
    ) && let Ok(text) = node.utf8_text(source)
    {
        let raw = text.lines().next().unwrap_or("").trim().to_string();
        if !raw.is_empty() {
            if let Some(binding) = parse_import_binding(&raw, lang) {
                import_bindings.push(binding);
            }
            imports.push(raw);
        }
    }

    // Track Rust `impl Foo { ... }` enclosing container for Layer 1 `Contains`/`Declares`.
    let mut next_parent: Option<String> = enclosing_parent.map(ToString::to_string);
    if lang == "rust"
        && kind_str == "impl_item"
        && let Some(ty_node) = node.child_by_field_name("type")
        && let Ok(ty_txt) = ty_node.utf8_text(source)
    {
        let cleaned = ty_txt
            .split('<')
            .next()
            .unwrap_or(ty_txt)
            .trim()
            .to_string();
        if !cleaned.is_empty() {
            next_parent = Some(cleaned);
        }
    }

    if let Some((sym_kind, name)) = extract_symbol_header(node, source, lang) {
        let start_line = u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX);
        let end_line = u32::try_from(node.end_position().row + 1).unwrap_or(u32::MAX);
        let signature = node
            .utf8_text(source)
            .ok()
            .and_then(|s| s.lines().next())
            .unwrap_or("")
            .trim()
            .to_string();

        let mut call_sites = Vec::new();
        collect_call_sites(node, source, &mut call_sites);
        call_sites.retain(|c| c.callee_name != name);

        let mut callees: Vec<String> = call_sites.iter().map(|c| c.callee_name.clone()).collect();
        callees.sort();
        callees.dedup();

        let def_use_edges = if matches!(sym_kind, CodeSymbolKind::Function | CodeSymbolKind::Method)
        {
            extract_intraprocedural_def_use(node, source)
        } else {
            Vec::new()
        };

        let container_for_children = matches!(
            sym_kind,
            CodeSymbolKind::Struct
                | CodeSymbolKind::Class
                | CodeSymbolKind::Trait
                | CodeSymbolKind::Interface
                | CodeSymbolKind::Enum
                | CodeSymbolKind::Module
        );
        if container_for_children {
            next_parent = Some(name.clone());
        }

        symbols.push(ExtractedSymbol {
            name,
            kind: sym_kind,
            parent_symbol: enclosing_parent.map(ToString::to_string),
            start_line,
            end_line,
            signature,
            callees,
            call_sites,
            def_use_edges,
        });
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_declarations(
            child,
            source,
            lang,
            next_parent.as_deref(),
            symbols,
            imports,
            import_bindings,
        );
    }
}

fn extract_symbol_header(
    node: Node<'_>,
    source: &[u8],
    lang: &str,
) -> Option<(CodeSymbolKind, String)> {
    let sym_kind = match (lang, node.kind()) {
        ("rust", "function_item") => CodeSymbolKind::Function,
        ("rust", "struct_item") => CodeSymbolKind::Struct,
        ("rust", "enum_item") => CodeSymbolKind::Enum,
        ("rust", "trait_item") => CodeSymbolKind::Trait,
        ("rust", "mod_item") => CodeSymbolKind::Module,
        ("typescript" | "tsx", "function_declaration") => CodeSymbolKind::Function,
        ("typescript" | "tsx", "method_definition") => CodeSymbolKind::Method,
        ("typescript" | "tsx", "class_declaration") => CodeSymbolKind::Class,
        ("typescript" | "tsx", "interface_declaration") => CodeSymbolKind::Interface,
        ("python", "function_definition") => CodeSymbolKind::Function,
        ("python", "class_definition") => CodeSymbolKind::Class,
        ("go", "function_declaration") => CodeSymbolKind::Function,
        ("go", "method_declaration") => CodeSymbolKind::Method,
        ("go", "type_spec") => CodeSymbolKind::Struct,
        _ => return None,
    };

    let name_node = node.child_by_field_name("name")?;
    let name = name_node.utf8_text(source).ok()?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    Some((sym_kind, name))
}

fn collect_call_sites(node: Node<'_>, source: &[u8], out: &mut Vec<ExtractedCallSite>) {
    if matches!(node.kind(), "call_expression" | "call")
        && let Some(func) = node.child_by_field_name("function")
        && let Ok(text) = func.utf8_text(source)
    {
        let raw_expr = text.trim().to_string();
        let line = u32::try_from(node.start_position().row + 1).unwrap_or(1);
        let (qualifier, callee_name) = split_qualified_callee(&raw_expr);
        if !callee_name.is_empty() && callee_name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            out.push(ExtractedCallSite {
                raw_expr,
                qualifier,
                callee_name,
                line,
            });
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_call_sites(child, source, out);
    }
}

fn split_qualified_callee(raw: &str) -> (Option<String>, String) {
    if let Some((prefix, tail)) = raw.rsplit_once("::") {
        let qual = prefix
            .trim()
            .trim_start_matches("crate::")
            .trim_start_matches("self::")
            .trim_start_matches("super::")
            .to_string();
        return (
            if qual.is_empty() { None } else { Some(qual) },
            tail.trim().to_string(),
        );
    }
    if let Some((prefix, tail)) = raw.rsplit_once('.') {
        let qual = prefix.trim().to_string();
        return (
            if qual.is_empty() || qual == "self" || qual == "this" {
                None
            } else {
                Some(qual)
            },
            tail.trim().to_string(),
        );
    }
    (None, raw.trim().to_string())
}

fn parse_import_binding(raw: &str, lang: &str) -> Option<ImportedBinding> {
    match lang {
        "rust" => {
            // e.g. `use crate::billing::compute_tax;` or `use crate::billing::{a, b};`
            let body = raw
                .trim()
                .strip_prefix("pub ")
                .unwrap_or(raw.trim())
                .strip_prefix("use ")?
                .trim_end_matches(';')
                .trim();
            if let Some((mod_part, brace_part)) = body.split_once("::{") {
                let syms: Vec<String> = brace_part
                    .trim_end_matches('}')
                    .split(',')
                    .map(|s| s.split(" as ").next().unwrap_or(s).trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let module_hint = mod_part
                    .trim_start_matches("crate::")
                    .trim_start_matches("super::")
                    .trim_start_matches("self::")
                    .replace("::", "/");
                return Some(ImportedBinding {
                    raw_statement: raw.to_string(),
                    module_hint,
                    imported_symbols: syms,
                });
            }
            let (mod_part, sym) = body.rsplit_once("::")?;
            let module_hint = mod_part
                .trim_start_matches("crate::")
                .trim_start_matches("super::")
                .trim_start_matches("self::")
                .replace("::", "/");
            let sym_clean = sym.split(" as ").next().unwrap_or(sym).trim().to_string();
            Some(ImportedBinding {
                raw_statement: raw.to_string(),
                module_hint,
                imported_symbols: vec![sym_clean],
            })
        }
        "typescript" | "tsx" => {
            // e.g. `import { computeTax } from "./billing";`
            let (_, after_from) = raw.split_once("from")?;
            let module_hint = after_from
                .trim()
                .trim_end_matches(';')
                .trim_matches(['"', '\''])
                .trim_start_matches("./")
                .trim_start_matches("../")
                .to_string();
            let mut syms = Vec::new();
            if let Some(start) = raw.find('{')
                && let Some(end) = raw[start..].find('}')
            {
                for item in raw[start + 1..start + end].split(',') {
                    let s = item.split(" as ").next().unwrap_or(item).trim();
                    if !s.is_empty() {
                        syms.push(s.to_string());
                    }
                }
            }
            Some(ImportedBinding {
                raw_statement: raw.to_string(),
                module_hint,
                imported_symbols: syms,
            })
        }
        "python" => {
            // e.g. `from billing import compute_tax, format_total`
            if let Some(rest) = raw.strip_prefix("from ")
                && let Some((mod_part, imp_part)) = rest.split_once(" import ")
            {
                let syms: Vec<String> = imp_part
                    .split(',')
                    .map(|s| s.split(" as ").next().unwrap_or(s).trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                return Some(ImportedBinding {
                    raw_statement: raw.to_string(),
                    module_hint: mod_part.trim().replace('.', "/"),
                    imported_symbols: syms,
                });
            }
            if let Some(rest) = raw.strip_prefix("import ") {
                let m = rest
                    .split(" as ")
                    .next()
                    .unwrap_or(rest)
                    .trim()
                    .replace('.', "/");
                return Some(ImportedBinding {
                    raw_statement: raw.to_string(),
                    module_hint: m,
                    imported_symbols: Vec::new(),
                });
            }
            None
        }
        "go" => {
            let trimmed = raw.trim().trim_matches('"');
            if trimmed.is_empty() {
                None
            } else {
                Some(ImportedBinding {
                    raw_statement: raw.to_string(),
                    module_hint: trimmed.to_string(),
                    imported_symbols: Vec::new(),
                })
            }
        }
        _ => None,
    }
}

/// Extracts bounded intraprocedural def-use chains within a single function/method AST node
/// (`ADR-0016` Layer 3: `dataflow_local` only; zero interprocedural or points-to analysis).
fn extract_intraprocedural_def_use(func_node: Node<'_>, source: &[u8]) -> Vec<LocalDefUse> {
    let mut defs: HashMap<String, u32> = HashMap::new();
    let mut edges: Vec<LocalDefUse> = Vec::new();
    let mut seen: HashSet<(String, u32, u32)> = HashSet::new();

    // First collect parameters and local variable declarations in source order, then match uses.
    walk_def_use(func_node, source, &mut defs, &mut edges, &mut seen);
    edges
}

fn walk_def_use(
    node: Node<'_>,
    source: &[u8],
    defs: &mut HashMap<String, u32>,
    edges: &mut Vec<LocalDefUse>,
    seen: &mut HashSet<(String, u32, u32)>,
) {
    let kind = node.kind();
    let line = u32::try_from(node.start_position().row + 1).unwrap_or(1);

    // Record local variable / parameter definitions.
    if matches!(
        kind,
        "let_declaration"
            | "variable_declarator"
            | "short_var_declaration"
            | "parameter"
            | "required_parameter"
    ) {
        if let Some(pat) = node
            .child_by_field_name("pattern")
            .or_else(|| node.child_by_field_name("name"))
            .or_else(|| node.child_by_field_name("left"))
            && let Ok(txt) = pat.utf8_text(source)
        {
            let var = txt
                .trim()
                .trim_start_matches("mut ")
                .split([':', ','])
                .next()
                .unwrap_or("")
                .trim();
            if is_simple_ident(var) {
                defs.insert(var.to_string(), line);
            }
        }
        // Walk RHS value before exiting so RHS uses prior defs.
        if let Some(val) = node
            .child_by_field_name("value")
            .or_else(|| node.child_by_field_name("right"))
        {
            walk_def_use(val, source, defs, edges, seen);
        }
        return;
    }

    // Python assignments: `x = expr`
    if kind == "assignment"
        && let Some(lhs) = node.child_by_field_name("left")
        && let Ok(txt) = lhs.utf8_text(source)
    {
        let var = txt.trim();
        if let Some(rhs) = node.child_by_field_name("right") {
            walk_def_use(rhs, source, defs, edges, seen);
        }
        if is_simple_ident(var) {
            defs.insert(var.to_string(), line);
        }
        return;
    }

    // Record identifier uses against previously defined local variables in this function.
    if matches!(kind, "identifier" | "shorthand_field_identifier")
        && let Ok(ident) = node.utf8_text(source)
        && let Some(&def_line) = defs.get(ident)
        && line >= def_line
        && seen.insert((ident.to_string(), def_line, line))
    {
        edges.push(LocalDefUse {
            var_name: ident.to_string(),
            def_line,
            use_line: line,
        });
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_def_use(child, source, defs, edges, seen);
    }
}

fn is_simple_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
