//! Multi-language Tree-sitter AST symbol & call-edge extractor (`T013`).

use crate::CodeGraphError;
use axion_storage::schema::CodeSymbolKind;
use std::path::Path;
use tree_sitter::{Language, Node, Parser};

/// Extracted symbol declaration from a single source file.
#[derive(Debug, Clone)]
pub struct ExtractedSymbol {
    pub name: String,
    pub kind: CodeSymbolKind,
    pub start_line: u32,
    pub end_line: u32,
    pub signature: String,
    /// Callee / referenced identifier names invoked inside this symbol's body.
    pub callees: Vec<String>,
}

/// Extracted file-level AST summary.
#[derive(Debug, Clone)]
pub struct ParsedFile {
    pub language: String,
    pub symbols: Vec<ExtractedSymbol>,
    pub imports: Vec<String>,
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

/// Parses `source` with Tree-sitter and extracts symbols, call sites, and imports.
pub fn parse_source_file(path: &Path, source: &str) -> Result<Option<ParsedFile>, CodeGraphError> {
    let Some((lang_name, language)) = language_for_path(path) else {
        return Ok(None);
    };

    let mut parser = Parser::new();
    parser
        .set_language(&language)
        .map_err(|err| CodeGraphError::Parse(format!("{}: {err}", path.display())))?;

    let tree = parser
        .parse(source, None)
        .ok_or_else(|| CodeGraphError::Parse(format!("failed to parse {}", path.display())))?;

    let mut symbols = Vec::new();
    let mut imports = Vec::new();
    let bytes = source.as_bytes();

    walk_declarations(
        tree.root_node(),
        bytes,
        lang_name,
        &mut symbols,
        &mut imports,
    );

    Ok(Some(ParsedFile {
        language: lang_name.to_string(),
        symbols,
        imports,
    }))
}

fn walk_declarations(
    node: Node<'_>,
    source: &[u8],
    lang: &str,
    symbols: &mut Vec<ExtractedSymbol>,
    imports: &mut Vec<String>,
) {
    let kind_str = node.kind();

    // Capture imports for dependency tracking.
    if matches!(
        kind_str,
        "use_declaration" | "import_statement" | "import_from_statement" | "import_spec"
    ) && let Ok(text) = node.utf8_text(source)
    {
        imports.push(text.lines().next().unwrap_or("").trim().to_string());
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

        let mut callees = Vec::new();
        collect_callees(node, source, &mut callees);
        callees.sort();
        callees.dedup();
        callees.retain(|c| c != &name);

        symbols.push(ExtractedSymbol {
            name,
            kind: sym_kind,
            start_line,
            end_line,
            signature,
            callees,
        });
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_declarations(child, source, lang, symbols, imports);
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

fn collect_callees(node: Node<'_>, source: &[u8], out: &mut Vec<String>) {
    if matches!(node.kind(), "call_expression" | "call")
        && let Some(func) = node.child_by_field_name("function")
        && let Ok(text) = func.utf8_text(source)
    {
        // Extract trailing symbol identifier (e.g. `foo::bar` -> `bar`, `obj.baz` -> `baz`).
        let ident = text.rsplit(['.', ':']).next().unwrap_or(text).trim();
        if !ident.is_empty() && ident.chars().all(|c| c.is_alphanumeric() || c == '_') {
            out.push(ident.to_string());
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_callees(child, source, out);
    }
}
